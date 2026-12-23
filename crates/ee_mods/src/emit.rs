//! The changed tables as the text `ee_data` compiles: CSV or YAML, with an id on every row and every reference
//! written as an id.
//!
//! Scripts work with the numbers the game holds. Here a new row gets an id, the epochs are put in the order of their
//! chain (this game's epochs go by their place in epochs.yaml) and every table that names a row of a table whose rows
//! changed is written too, since a number that named nothing may name a new row now. `verify` compiles the result and
//! compares it with the rows the scripts left.

use crate::database::{failure_text, listed, reader, Database, Source, TECH_TREE};
use crate::kinds::word_of;
use crate::rules::REFERENCES;
use crate::table::{read_number, text_of, write_number, FieldId, ModTable, Slot};
use ee_data::content::{Content, Index};
use ee_data::generated::rules_gen::DOCUMENTS;
use ee_data::generated::specs_gen::{FORMAT_VERSION, TABLES};
use ee_data::node::{Bytes, Kind, Node};
use ee_data::rules::Rules;
use ee_data::spec::{table, Container, Field, Ref, Table, Type};
use ee_data::text::{is_id, quote_text};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

const EPOCHS: &str = "epochs";
const MUSIC: &str = "dbmusic";

/// The tables' texts by name.
pub type Texts = BTreeMap<&'static str, Vec<u8>>;

/// The letters and digits of a text in lower case, an underscore between its words.
pub fn words(text: &str) -> String {
    let lower = text.to_ascii_lowercase();
    let parts = lower.split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty());
    parts.collect::<Vec<_>>().join("_")
}

/// An id made from a name, that is not `used` yet; `word` goes in front of one that no id starts like.
pub fn next_id(name: &str, word: &str, used: &mut BTreeSet<Bytes>) -> Bytes {
    let mut base = words(name);
    if !is_id(base.as_bytes()) {
        base = format!("{word}_{base}").trim_end_matches('_').to_string();
    }
    let id = std::iter::once(base.clone()).chain((2..).map(|n| format!("{base}_{n}")));
    let id = id.map(Bytes::from).find(|id| !used.contains(id)).expect("endless");
    used.insert(id.clone());
    id
}

fn used_ids(t: &ModTable) -> BTreeSet<Bytes> {
    t.rows.iter().filter_map(|r| r.id.clone()).collect()
}

/// The row's id: made from its name when it has none; None for a row that is not listed.
fn name_among(t: &mut ModTable, i: usize, used: &mut BTreeSet<Bytes>) -> Option<Bytes> {
    if !listed(t, i) {
        t.rows[i].id = None;
    } else if t.rows[i].id.is_none() {
        let name = t.row_name(i);
        t.rows[i].id = Some(next_id(name.trim_start_matches('#'), word_of(t.spec.name), used));
    }
    t.rows[i].id.clone()
}

pub fn name_row(t: &mut ModTable, i: usize) -> Option<Bytes> {
    let mut used = used_ids(t);
    name_among(t, i, &mut used)
}

/// Gives every listed row without an id one.
fn name_rows(t: &mut ModTable) {
    let mut used = used_ids(t);
    for i in 0..t.rows.len() {
        name_among(t, i, &mut used);
    }
}

/// Whether other rows are listed than in the game's own text, or at other places.
fn rows_moved(t: &ModTable, base: &Index) -> bool {
    let now = keys_of(t, false);
    now.len() != base.ids.len() || now.iter().any(|(key, id)| base.ids.get(key) != Some(id))
}

/// A table's ids by key, as `Content` indexes them; `epochs_only`: the tech tree's epochs alone.
pub fn keys_of(t: &ModTable, epochs_only: bool) -> BTreeMap<i64, Bytes> {
    let mut keys = BTreeMap::new();
    for (i, row) in t.rows.iter().enumerate() {
        let key = if t.is_tech_tree() { t.number(i, "mID") } else { i as i64 };
        if let Some(id) = row.id.as_ref().filter(|_| row.is_epoch || !epochs_only) {
            keys.insert(key, id.clone());
        }
    }
    keys
}

// ---- the epochs' order

/// Puts the epochs in the order of `chain` (the epochs' numbers) and gives each the number of its place, wherever a
/// table keeps one. An epoch out of the chain goes, with its technologies: what named it names none, and what was
/// obsolete from it on never is.
fn order_epochs(tables: &mut BTreeMap<&'static str, ModTable>, chain: &[i64]) {
    let count = tables[TECH_TREE].epochs().count();
    let mut places: Vec<Option<i64>> = vec![None; count];
    for (place, number) in chain.iter().enumerate() {
        places[*number as usize] = Some(place as i64);
    }
    let never = chain.len() as f64;
    let place_of = |v: f64, none: f64| match places.get(v as usize) {
        Some(place) if v >= 0.0 => place.map_or(none, |p| p as f64),
        _ => v,
    };
    for t in tables.values_mut() {
        let holes: Vec<bool> = (0..t.rows.len()).map(|i| !listed(t, i)).collect();
        for r in t.spec.refs.iter().filter(|r| matches!(r.table, EPOCHS | TECH_TREE)) {
            let Some(f) = t.spec.find_field(r.field) else { continue };
            // (an empty row names nothing, whatever its bytes)
            for (row, _) in t.rows.iter_mut().zip(&holes).filter(|(_, hole)| !**hole) {
                for k in 0..f.count as usize {
                    let old = read_number(&row.record, f, k);
                    // a technology's id of 0 is none, not the first epoch
                    let new = match (r.table, r.from_one) {
                        (EPOCHS, true) if old >= 1.0 => place_of(old - 1.0, -1.0) + 1.0,
                        (EPOCHS, false) if old == count as f64 => never,
                        (EPOCHS, false) => place_of(old, never),
                        (TECH_TREE, _) if old >= 1.0 => place_of(old, 0.0),
                        _ => old,
                    };
                    if new != old {
                        write_number(&mut row.record, f, k, new);
                    }
                }
            }
        }
    }
    let tree = tables.get_mut(TECH_TREE).expect("the epochs are read");
    let heads: Vec<usize> = tree.epochs().collect();
    let mut rows = Vec::with_capacity(tree.rows.len());
    for (place, number) in chain.iter().enumerate() {
        let head = *heads.iter().find(|&&h| tree.number(h, "mID") == *number).expect("the chain holds epochs");
        for (field, value) in [("mEpoch", place), ("mNextEpoch", place + 1)] {
            tree.set_number(head, field, value as i64);
        }
        rows.push(head..tree.group_end(head));
        tree.set_number(head, "mID", -1 - place as i64); // (no old number, by which the others are still found)
    }
    let old = std::mem::take(&mut tree.rows);
    tree.rows = rows.into_iter().flat_map(|group| old[group].to_vec()).collect();
    let heads: Vec<usize> = tree.epochs().collect();
    for (place, head) in heads.into_iter().enumerate() {
        tree.set_number(head, "mID", place as i64);
    }
}

// ---- the epochs' songs

/// The songs of each epoch, by the epochs' numbers: epochs.yaml's lists, with what scripts changed in dbmusic's flags.
fn songs(tables: &BTreeMap<&'static str, ModTable>) -> Vec<Vec<Bytes>> {
    let tree = &tables[TECH_TREE];
    let list = |head: usize| {
        let songs = tree.rows[head].text.as_ref().and_then(|t| t.find(b"music")).filter(|m| m.kind == Kind::List);
        songs.map_or_else(Vec::new, |m| m.items.iter().map(|s| s.text.clone()).collect())
    };
    let mut by_number: Vec<(i64, Vec<Bytes>)> = tree.epochs().map(|h| (tree.number(h, "mID"), list(h))).collect();
    by_number.sort_by_key(|(number, _)| *number);
    let mut lists: Vec<Vec<Bytes>> = by_number.into_iter().map(|(_, songs)| songs).collect();
    if let Some(music) = tables.get(MUSIC).filter(|m| m.changed) {
        let flags = music.spec.epoch_flags.and_then(|f| music.spec.find_field(f)).expect("dbmusic has epoch flags");
        let ids: BTreeSet<&Bytes> = music.rows.iter().filter_map(|r| r.id.as_ref()).collect();
        for (epoch, songs) in lists.iter_mut().enumerate() {
            songs.retain(|s| ids.contains(s));
            if epoch >= flags.count as usize {
                continue; // no flag stands for it: it has its source's songs
            }
            for row in &music.rows {
                let Some(id) = &row.id else { continue };
                match (read_number(&row.record, flags, epoch) != 0.0, songs.iter().position(|s| s == id)) {
                    (true, None) => songs.push(id.clone()),
                    (false, Some(at)) => drop(songs.remove(at)),
                    _ => {}
                }
            }
        }
    }
    lists
}

/// dbmusic's flags as the songs lists give them, in the epochs' final order.
fn set_flags(music: &mut ModTable, songs: &[Vec<Bytes>]) {
    let flags = music.spec.epoch_flags.and_then(|f| music.spec.find_field(f)).expect("dbmusic has epoch flags");
    for row in &mut music.rows {
        for epoch in 0..flags.count as usize {
            let plays = songs.get(epoch).is_some_and(|s| row.id.as_ref().is_some_and(|id| s.contains(id)));
            write_number(&mut row.record, flags, epoch, f64::from(u8::from(plays)));
        }
    }
}

// ---- cells

/// One value of a row as text.
struct Cell {
    text: Vec<u8>,
    is_text: bool,
}

/// A field's values: one, a list of them, or a list of pairs.
enum Values {
    One(Cell),
    Many(Vec<Cell>),
    Pairs(Vec<[Cell; 2]>),
}

struct Writer<'a> {
    tables: &'a BTreeMap<&'static str, ModTable>,
    /// The ids by key of every table that a written one refers to.
    keys: BTreeMap<&'static str, BTreeMap<i64, Bytes>>,
    attributes: BTreeMap<Vec<u8>, i64>,
}

fn number_cell(v: f64, ty: Type) -> Cell {
    let is_float = matches!(ty, Type::F32 | Type::PairF32);
    let text = if is_float { format!("{}", v as f32) } else { format!("{}", v as i64) };
    Cell { text: text.into_bytes(), is_text: false }
}

impl Writer<'_> {
    fn reference(&self, r: &Ref, v: f64, ty: Type) -> Cell {
        let (keys, n) = (&self.keys[r.table], v as i64);
        let text = |t: &[u8]| Cell { text: t.to_vec(), is_text: false };
        if r.never && n == keys.len() as i64 {
            return text(b"never");
        }
        if r.from_one && n == 0 {
            return text(b"none");
        }
        let none = r.none.iter().any(|&x| x as i64 == n);
        keys.get(&(n - i64::from(r.from_one))).filter(|_| !none).map_or_else(|| number_cell(v, ty), |id| text(id))
    }

    /// The row's fields with a value to say: a number that is 0 is left out, as the compiler takes it.
    fn fields(&self, t: &ModTable, i: usize, spec: &'static Table) -> Vec<(&'static str, Values)> {
        let row = &t.rows[i];
        let mut out = Vec::new();
        for f in spec.record.fields {
            if spec.epoch_flags == Some(f.name) || spec.levels_field == Some(f.name) {
                continue;
            }
            if f.ty == Type::Str {
                let text = text_of(&row.record[f.offset as usize..][..f.count as usize]).to_vec();
                if !text.is_empty() {
                    out.push((f.name, Values::One(Cell { text, is_text: true })));
                }
                continue;
            }
            if spec
                .derived
                .iter()
                .any(|d| d.field == f.name && d.a as i64 * t.number(i, "mID") + d.b as i64 == t.number(i, f.name))
            {
                continue;
            }
            let r = spec.find_ref(f.name);
            let cell = |k| {
                let v = read_number(&row.record, f, k);
                r.map_or_else(|| number_cell(v, f.ty), |r| self.reference(r, v, f.ty))
            };
            if f.ty == Type::PairF32 {
                out.push((
                    f.name,
                    Values::Pairs((0..f.count as usize).map(|k| [cell(2 * k), cell(2 * k + 1)]).collect()),
                ));
            } else if f.count > 1 {
                out.push((f.name, Values::Many((0..f.count as usize).map(cell).collect())));
            } else {
                let own = spec.self_field == Some(f.name);
                let v = read_number(&row.record, f, 0);
                let implied = if own { v == (i as i64 + spec.self_offset as i64) as f64 } else { is_plain_zero(v) };
                // (an id of row 0 says more than the 0 it stands for, but both compile to it)
                if !implied {
                    out.push((f.name, Values::One(cell(0))));
                }
            }
        }
        out
    }

    fn list(&self, spec: &'static Table, list: &[u32]) -> Vec<Cell> {
        let ty = if spec.list_signed { Type::S32 } else { Type::U32 };
        let value = |v: &u32| if spec.list_signed { *v as i32 as f64 } else { *v as f64 };
        let r = spec.find_ref("@list");
        let cell = |v: &u32| r.map_or_else(|| number_cell(value(v), ty), |r| self.reference(r, value(v), ty));
        list.iter().map(cell).collect()
    }

    // ---- CSV

    fn csv(&self, t: &ModTable) -> Vec<u8> {
        let spec = t.spec;
        let mut rows: Vec<BTreeMap<(usize, usize), Vec<u8>>> = Vec::new();
        let mut names: BTreeMap<(usize, usize), String> = BTreeMap::new();
        for i in (0..t.rows.len()).filter(|&i| listed(t, i) && !t.rows[i].is_epoch) {
            let mut cells = BTreeMap::new();
            let mut put = |field: usize, k: usize, name: String, cell: Cell| {
                if !cell.text.is_empty() {
                    names.entry((field, k)).or_insert(name);
                    cells.insert((field, k), quote_csv(&cell.text));
                }
            };
            let plain = |text: Vec<u8>| Cell { text, is_text: false };
            let mut place = i;
            if t.is_tech_tree() {
                let head = t.group_head(i);
                place = i - head - 1;
                put(0, 0, "epoch".to_string(), plain(t.rows[head].id.as_ref().map_or_else(Vec::new, |id| id.to_vec())));
            }
            put(1, 0, "row".to_string(), plain(place.to_string().into_bytes()));
            put(2, 0, "id".to_string(), plain(t.rows[i].id.as_ref().map_or_else(Vec::new, |id| id.to_vec())));
            let mut at = 3;
            for name in (0..).map_while(|n| (n < spec.lead.len() * 2).then(|| t.name_at(FieldId(n)))) {
                let Slot::Lead { first, stride, count } = name.slot else { break };
                let single = spec.lead.contains(&name.layout);
                for k in 0..count {
                    let column = if single { name.layout.to_string() } else { format!("{}[{k}]", name.layout) };
                    put(at, k, column, Cell { text: t.rows[i].lead[first + stride * k].clone(), is_text: true });
                }
                at += 1;
            }
            let order = |name: &str| at + spec.record.fields.iter().position(|f| f.name == name).unwrap_or(0);
            for (name, values) in self.fields(t, i, spec) {
                let field = order(name);
                match values {
                    Values::One(cell) => put(field, 0, name.to_string(), cell),
                    Values::Many(cells) => {
                        for (k, cell) in cells.into_iter().enumerate() {
                            put(field, k, format!("{name}[{k}]"), cell);
                        }
                    }
                    Values::Pairs(pairs) => {
                        for (k, [a, b]) in pairs.into_iter().enumerate() {
                            put(field, 2 * k, format!("{name}[{k}][0]"), a);
                            put(field, 2 * k + 1, format!("{name}[{k}][1]"), b);
                        }
                    }
                }
            }
            if let Some(list) = spec.list_name {
                for (k, cell) in self.list(spec, &t.rows[i].list).into_iter().enumerate() {
                    put(at + spec.record.fields.len(), k, format!("{list}[{k}]"), cell);
                }
            }
            rows.push(cells);
        }
        let mut out = format!("#eedata {}\n#format {FORMAT_VERSION}\n", spec.name).into_bytes();
        if !t.is_tech_tree() {
            out.extend_from_slice(format!("#rows {}\n", t.rows.len()).as_bytes());
        }
        if names.is_empty() {
            names.insert((1, 0), "row".to_string());
            names.insert((2, 0), "id".to_string());
        }
        let header: Vec<&[u8]> = names.values().map(String::as_bytes).collect();
        out.extend_from_slice(&header.join(&b","[..]));
        out.push(b'\n');
        for cells in rows {
            let line: Vec<&[u8]> = names.keys().map(|at| cells.get(at).map_or(&b""[..], |c| c)).collect();
            out.extend_from_slice(&line.join(&b","[..]));
            out.push(b'\n');
        }
        out
    }

    // ---- YAML

    fn record(&self, t: &ModTable, i: usize, spec: &'static Table, own: Vec<(&str, Node)>, out: &mut Vec<u8>) {
        let mut entries: Vec<(&str, Node)> = Vec::new();
        entries.push(("id", plain(t.rows[i].id.as_ref().map_or(&b""[..], |id| id))));
        entries.extend(own);
        let node = |c: Cell| Node::scalar(c.text, c.is_text, 0);
        let list = |cells: Vec<Cell>| list_node(cells.into_iter().map(node).collect());
        for (name, values) in self.fields(t, i, spec) {
            let value = match values {
                Values::One(cell) => node(cell),
                Values::Many(cells) => list(cells),
                Values::Pairs(pairs) => list_node(pairs.into_iter().map(|p| list(p.into())).collect()),
            };
            entries.push((name, value));
        }
        if let Some(levels) = self.levels(t, i) {
            entries.push((spec.levels_key.expect("the levels have a key"), levels));
        }
        if let Some(name) = spec.list_name {
            entries.push((name, list(self.list(spec, &t.rows[i].list))));
        }
        for (n, (key, value)) in entries.iter().enumerate() {
            out.extend_from_slice(if n == 0 { b"  - " } else { b"    " });
            write_entry(key.as_bytes(), value, 4, out);
        }
    }

    fn yaml(&self, t: &ModTable) -> Vec<u8> {
        let mut out = format!("eedata: {}\nformat: {FORMAT_VERSION}\nrows: {}\nrecords:\n", t.spec.name, t.rows.len());
        if !(0..t.rows.len()).any(|i| listed(t, i)) {
            out = out.replace("records:\n", "records: []\n");
        }
        let mut out = out.into_bytes();
        for i in (0..t.rows.len()).filter(|&i| listed(t, i)) {
            self.record(t, i, t.spec, vec![("row", plain(i.to_string().as_bytes()))], &mut out);
        }
        out
    }

    fn epochs(&self, tree: &ModTable, songs: &[Vec<Bytes>]) -> Vec<u8> {
        let mut out = format!("eedata: {EPOCHS}\nformat: {FORMAT_VERSION}\nrecords:\n").into_bytes();
        for (place, head) in tree.epochs().enumerate() {
            let slots = tree.group_end(head) - head - 1;
            let mut own = vec![
                ("slots", plain(slots.to_string().as_bytes())),
                ("music", list_node(songs[place].iter().map(|s| plain(s)).collect())),
            ];
            if let Some(citizen) = tree.rows[head].text.as_ref().and_then(|t| t.find(b"citizen")) {
                own.push(("citizen", citizen.clone()));
            }
            self.record(tree, head, table(EPOCHS), own, &mut out);
        }
        out
    }

    /// A civilization attribute's levels: the text's own entries with the record's values, then the levels a script
    /// set that the text has no entry for. An entry past the record's levels is the game's alone and stays.
    fn levels(&self, t: &ModTable, i: usize) -> Option<Node> {
        let f: &Field = t.spec.levels_field.and_then(|f| t.spec.find_field(f))?;
        let record = &t.rows[i].record;
        let own = t.rows[i].text.as_ref().and_then(|text| text.find(t.spec.levels_key?.as_bytes()));
        let values = |k: usize| [0, 1].map(|j| read_number(record, f, 2 * k + j));
        let mut entries = Vec::new();
        let mut done = BTreeSet::new();
        for entry in own.filter(|l| l.kind == Kind::List).map_or(&[][..], |l| &l.items) {
            let by_attribute = entry.find(b"attribute").and_then(|a| self.attributes.get(&a.text[..]).copied());
            let by_level = || entry.find(b"level").and_then(|l| std::str::from_utf8(&l.text).ok()?.parse().ok());
            let level = by_attribute.or_else(by_level).unwrap_or(0);
            if !(1..=f.count as i64).contains(&level) {
                entries.push(entry.clone());
                continue;
            }
            done.insert(level);
            let name = ["attribute", "level"].into_iter().find_map(|k| Some((k, entry.find(k.as_bytes())?.clone())));
            entries.push(level_node(name, values(level as usize - 1)));
        }
        for level in (1..=f.count as i64).filter(|l| !done.contains(l)) {
            let v = values(level as usize - 1);
            if !v.iter().all(|v| is_plain_zero(*v)) {
                let attribute = self.attributes.iter().find(|(_, l)| **l == level);
                let name = attribute
                    .map_or_else(|| ("level", plain(level.to_string().as_bytes())), |(id, _)| ("attribute", plain(id)));
                entries.push(level_node(Some(name), v));
            }
        }
        Some(list_node(entries))
    }
}

fn is_plain_zero(v: f64) -> bool {
    v == 0.0 && v.is_sign_positive()
}

fn plain(text: &[u8]) -> Node {
    Node::scalar(text.to_vec(), false, 0)
}

fn list_node(items: Vec<Node>) -> Node {
    Node { items, ..Node::collection(Kind::List, 0) }
}

fn level_node(name: Option<(&'static str, Node)>, [value, bonus]: [f64; 2]) -> Node {
    let number = |v| plain(&number_cell(v, Type::F32).text);
    let entries: Vec<(&str, Node)> =
        name.into_iter().chain([("value", number(value)), ("bonus", number(bonus))]).collect();
    let keys: Vec<Bytes> = entries.iter().map(|(k, _)| Bytes::from(k.to_string())).collect();
    let items = entries.into_iter().map(|(_, v)| v).collect();
    Node { keys: keys.into(), items, ..Node::collection(Kind::Map, 0) }
}

fn quote_csv(text: &[u8]) -> Vec<u8> {
    if !text.iter().any(|c| matches!(c, b',' | b'"' | b'\n' | b'\r')) && text.trim_ascii() == text {
        return text.to_vec();
    }
    let mut out = vec![b'"'];
    for &c in text {
        out.extend(std::iter::repeat_n(c, if c == b'"' { 2 } else { 1 }));
    }
    out.push(b'"');
    out
}

fn write_flow(node: &Node, out: &mut Vec<u8>) {
    match node.kind {
        Kind::List => {
            out.push(b'[');
            for (i, item) in node.items.iter().enumerate() {
                out.extend_from_slice(if i == 0 { b"" } else { b", " });
                write_flow(item, out);
            }
            out.push(b']');
        }
        Kind::Scalar if node.quoted => out.extend_from_slice(&quote_text(&node.text)),
        Kind::Scalar => out.extend_from_slice(&node.text),
        _ => out.push(b'~'),
    }
}

/// `key: value` and what is below it, `indent` the column of the key.
fn write_entry(key: &[u8], value: &Node, indent: usize, out: &mut Vec<u8>) {
    let pad = |out: &mut Vec<u8>, n: usize| out.extend(std::iter::repeat_n(b' ', n));
    out.extend_from_slice(key);
    out.push(b':');
    if value.kind == Kind::Map && value.items.is_empty() {
        out.extend_from_slice(b" {}\n");
    } else if value.kind == Kind::Map {
        out.push(b'\n');
        for (k, v) in value.keys.iter().zip(&value.items) {
            pad(out, indent + 2);
            write_entry(k, v, indent + 2, out);
        }
    } else if value.kind == Kind::List && value.items.iter().any(|v| v.kind == Kind::Map) {
        out.push(b'\n');
        for item in &value.items {
            for (n, (k, v)) in item.keys.iter().zip(&item.items).enumerate() {
                pad(out, indent + 2);
                out.extend_from_slice(if n == 0 { b"- " } else { b"  " });
                write_entry(k, v, indent + 4, out);
            }
        }
    } else {
        out.push(b' ');
        write_flow(value, out);
        out.push(b'\n');
    }
}

// ---- the rules documents

/// Takes what names one of `gone` (a table and a row's id) out of the document's lists -> whether anything was.
fn prune(document: &str, node: &mut Node, gone: &BTreeSet<(&str, Bytes)>) -> bool {
    let is_gone = |key: &[u8], id: &Node| {
        let mut of = REFERENCES.iter().filter(|r| r.0 == document && r.1.as_bytes() == key);
        of.any(|r| gone.contains(&(r.2, id.text.clone())))
    };
    let mut changed = false;
    for (list, value) in node.keys.iter().zip(&mut node.items) {
        if value.kind == Kind::Map {
            changed |= prune(document, value, gone);
        }
        value.items.retain_mut(|entry| {
            if entry.kind != Kind::Map {
                let goes = value.kind == Kind::List && is_gone(list, entry);
                changed |= goes;
                return !goes;
            }
            // (an attribute without what it applies would be an upgrade that does nothing)
            let had = entry.find(b"applies").map(|a| a.items.len());
            let inside = prune(document, entry, gone);
            let emptied = had.is_some_and(|n| n > 0) && entry.find(b"applies").is_some_and(|a| a.items.is_empty());
            let goes = emptied || entry.keys.iter().zip(&entry.items).any(|(key, id)| is_gone(key, id));
            changed |= inside || goes;
            !goes
        });
    }
    changed
}

/// The rules documents that scripts changed, and those that named rows the mods took out, without these.
fn documents(db: &mut Database, moved: &BTreeSet<&str>) -> Result<Texts, String> {
    let mut gone = BTreeSet::new();
    for (_, _, name) in REFERENCES.iter().filter(|r| moved.contains(r.2)) {
        let base = db.ids(name)?;
        let ids: BTreeSet<&Bytes> = db.tables[name].rows.iter().filter_map(|r| r.id.as_ref()).collect();
        gone.extend(base.ids.values().filter(|id| !ids.contains(id)).map(|id| (*name, id.clone())));
    }
    for name in DOCUMENTS.iter().filter(|name| !gone.is_empty() && REFERENCES.iter().any(|r| r.0 == **name)) {
        let document = db.rules(name)?;
        document.changed |= prune(name, &mut document.node, &gone);
    }
    let write = |document: &Node| {
        let mut out = Vec::new();
        for (key, value) in document.keys.iter().zip(&document.items) {
            write_entry(key, value, 0, &mut out);
        }
        out
    };
    Ok(db.rules.iter().filter(|(_, d)| d.changed).map(|(name, d)| (*name, write(&d.node))).collect())
}

// ---- all of it

/// Whether the table names rows of one of `targets`.
fn refers_to(spec: &Table, targets: &BTreeSet<&str>) -> bool {
    spec.refs.iter().any(|r| targets.contains(r.table))
}

/// Writes the tables the scripts changed, and those that follow from them. `db`'s rows are left as the written texts
/// give them.
pub fn emit(db: &mut Database) -> Result<Texts, String> {
    if !db.tables.values().any(|t| t.changed) {
        return documents(db, &BTreeSet::new());
    }
    db.tech_tree()?; // (epochs.yaml's songs name dbmusic's rows)
    let mut written: BTreeSet<&'static str> = db.tables.values().filter(|t| t.changed).map(|t| t.spec.name).collect();
    let mut moved: BTreeSet<&str> = BTreeSet::new();
    for name in &written {
        let base = db.ids(name)?;
        let t = db.tables.get_mut(name).expect("a changed table is read");
        name_rows(t);
        if rows_moved(t, &base) {
            moved.insert(name);
            if *name == TECH_TREE {
                moved.insert(EPOCHS);
            }
        }
    }
    let chain = Database::chain(&db.tables[TECH_TREE])?;
    let all_stay = chain.len() == db.tables[TECH_TREE].epochs().count();
    let in_order = all_stay && chain.iter().enumerate().all(|(i, n)| i as i64 == *n);
    if !in_order {
        moved.extend([EPOCHS, TECH_TREE]);
    }
    if written.contains(MUSIC) || moved.contains(EPOCHS) {
        db.open(MUSIC)?;
    }
    for spec in TABLES.iter().filter(|t| !t.text_only) {
        if refers_to(spec, &moved) {
            db.open(spec.name)?;
            written.insert(spec.name);
        }
    }
    let by_number = songs(&db.tables);
    if !in_order {
        order_epochs(&mut db.tables, &chain);
        written.insert(TECH_TREE);
    }
    let songs: Vec<Vec<Bytes>> = chain.iter().map(|n| by_number[*n as usize].clone()).collect();
    if let Some(music) = db.tables.get_mut(MUSIC) {
        set_flags(music, &songs);
    }
    // the ids of every table that a written one names a row of
    let specs = written.iter().map(|n| table(n)).chain([table(EPOCHS)]);
    let targets: BTreeSet<&'static str> = specs.flat_map(|s| s.refs.iter().map(|r| r.table)).collect();
    let mut keys = BTreeMap::new();
    for target in targets {
        let read = db.tables.get(if target == EPOCHS { TECH_TREE } else { target });
        let ids = match read {
            Some(t) => keys_of(t, target == EPOCHS),
            None => db.ids(target)?.ids.clone(),
        };
        keys.insert(target, ids);
    }
    let attributes =
        if written.iter().any(|n| table(n).levels_field.is_some()) { db.attributes()? } else { BTreeMap::new() };
    let mut texts = documents(db, &moved)?;
    let writer = Writer { tables: &db.tables, keys, attributes };
    for name in &written {
        let t = &writer.tables[name];
        texts.insert(name, if t.spec.yaml { writer.yaml(t) } else { writer.csv(t) });
    }
    if written.contains(TECH_TREE) || written.contains(MUSIC) {
        texts.insert(EPOCHS, writer.epochs(&writer.tables[TECH_TREE], &songs));
    }
    Ok(texts)
}

/// The game's texts with the written ones in their place.
pub fn merged(source: &Source, texts: Arc<Texts>) -> Source {
    let source = source.clone();
    Arc::new(move |name| texts.get(name).cloned().or_else(|| source(name)))
}

/// Compiles the written tables and compares them with the rows the scripts left, and reads the rules documents. A difference is a fault of `emit`'s
/// or a row the text cannot say.
pub fn verify(db: &Database, source: &Source, texts: &Arc<Texts>) -> Result<(), String> {
    let mut content = Content::new(reader(&merged(source, texts.clone())));
    let compiled = texts
        .keys()
        .filter(|n| !DOCUMENTS.contains(n))
        .map(|n| if *n == EPOCHS { TECH_TREE } else { n })
        .collect::<BTreeSet<_>>();
    for name in compiled {
        let got = content.compile(table(name)).map_err(|e| failure_text(&e))?;
        let want = db.tables[name].save();
        if got != want {
            let at = got.iter().zip(&want).take_while(|(a, b)| a == b).count();
            return Err(format!("{name}: {}", describe(&db.tables[name], &got, at)));
        }
    }
    if texts.is_empty() {
        return Ok(());
    }
    Rules::default().load(&mut content).map_err(|e| failure_text(&e))
}

/// The first row and field in which compiled bytes differ from a table's.
fn describe(t: &ModTable, got: &[u8], at: usize) -> String {
    let Some(other) = ModTable::load(t.spec, got).filter(|o| o.rows.len() == t.rows.len()) else {
        return format!("its text compiles to other rows (byte {at})");
    };
    for (i, (a, b)) in t.rows.iter().zip(&other.rows).enumerate() {
        let field = t.spec.record.fields.iter().find(|f| {
            let bytes = f.offset as usize..f.offset as usize + f.ty.size() * f.count as usize;
            a.record[bytes.clone()] != b.record[bytes]
        });
        if field.is_some() || a.list != b.list || a.lead != b.lead || a.record != b.record {
            let field = field.map_or("its texts, its list or a byte of no field", |f| f.name);
            return format!("\"{}\" (row {i}) compiles to another value: {field}", t.row_name(i));
        }
    }
    let grouped = t.spec.container == Container::Techtree;
    format!("its text compiles to other bytes (byte {at}{})", if grouped { ", an epoch's technologies" } else { "" })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_made_from_names_and_never_repeat() {
        let mut used = BTreeSet::new();
        let mut id = |name: &str| String::from_utf8(next_id(name, "unit", &mut used).to_vec()).unwrap();
        assert_eq!(id("Res - Wild Aurochs"), "res_wild_aurochs");
        assert_eq!(id("res wild  aurochs!"), "res_wild_aurochs_2");
        assert_eq!(id("7th"), "unit_7th");
        assert_eq!(id("---"), "unit");
        assert_eq!(id("Ü"), "unit_2");
    }

    fn game_data() -> Source {
        let db = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/db");
        Arc::new(move |name| {
            ["yaml", "csv"].iter().find_map(|ext| std::fs::read(db.join(format!("{name}.{ext}"))).ok())
        })
    }

    /// The whole of the game's data goes through the writer and comes back as the same bytes.
    #[test]
    fn every_table_is_written_as_it_was_read() {
        let source = game_data();
        let mut db = Database::new(&source);
        for spec in TABLES.iter().filter(|t| !t.text_only) {
            db.open(spec.name).unwrap().changed = true;
        }
        let before: BTreeMap<_, _> = db.tables.iter().map(|(name, t)| (*name, t.save())).collect();
        let texts = Arc::new(emit(&mut db).unwrap());
        assert_eq!(texts.len(), before.len() + 1, "every table and epochs.yaml");
        verify(&db, &source, &texts).unwrap();
        let mut content = Content::new(reader(&source));
        for (name, bytes) in before {
            assert!(content.compile(table(name)).unwrap() == bytes, "{name}: read and saved as it was");
            assert!(db.tables[name].save() == bytes, "{name}: written as it was");
        }
    }

    #[test]
    fn csv_cells_are_quoted_where_they_must_be() {
        assert_eq!(quote_csv(b"a b"), b"a b");
        assert_eq!(quote_csv(b"a,\"b\""), b"\"a,\"\"b\"\"\"");
        assert_eq!(quote_csv(b" a"), b"\" a\"");
    }

    #[test]
    fn nested_yaml_reads_back() {
        let text = "a:\n  b: 1\n  c: [x, \"y, z\"]\nl:\n  - k: 1\n    v: 2\n  - k: 3\ne: []\n";
        let doc = ee_data::text::parse_yaml(text.as_bytes()).unwrap();
        let mut out = Vec::new();
        for (k, v) in doc.keys.iter().zip(&doc.items) {
            write_entry(k, v, 0, &mut out);
        }
        let again = ee_data::text::parse_yaml(&out).unwrap();
        assert_eq!(String::from_utf8_lossy(&out), text);
        assert_eq!(again.keys, doc.keys);
    }
}
