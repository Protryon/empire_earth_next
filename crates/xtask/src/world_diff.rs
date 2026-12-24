//! `world-diff A B`: two dumps of a whole World (EE-SIM `--dump-* FILE.world`, its Debug text), compared field by field.
//!
//! A loaded game holds the same records as the game that was saved, but under other keys: its arenas and handle tables
//! were filled in another order. So a key is never compared by its value. The records two keys name are paired and
//! compared once, wherever they were first met, and a key that leads to another partner later is a difference.
//! Units are paired by their saved id from the start; other records only through the keys that name them.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt::Write;

type Id = u32;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    /// a number, a name, a string
    Leaf,
    /// `Name { field: value }`
    Struct,
    /// `Name(value)`, `(value)`
    Tuple,
    List,
    Map,
    Set,
}

struct Node {
    kind: Kind,
    /// the leaf's text, or the type's name
    text: (u32, u32),
    /// into `Dump::children`
    children: (u32, u32),
}

/// One dump's parse tree and the records its keys name.
struct Dump<'a> {
    text: &'a str,
    nodes: Vec<Node>,
    /// a field's name or a map's key (as its node), and the value
    children: Vec<(Label, Id)>,
    root: Id,
    /// (arena key type, index, generation) -> the record
    slots: HashMap<(&'a str, u32, u32), Id>,
    /// an issued handle's number -> the record
    handles: HashMap<u64, Id>,
    /// a record's table, for the count of the unpaired ones
    tables: Vec<(&'a str, Id)>,
}

#[derive(Clone, Copy)]
enum Label {
    None,
    Field(u32, u32),
    Key(Id),
}

struct Parser<'a> {
    text: &'a [u8],
    at: usize,
    nodes: Vec<Node>,
    children: Vec<(Label, Id)>,
}

impl Parser<'_> {
    fn space(&mut self) {
        while self.text.get(self.at).is_some_and(|c| c.is_ascii_whitespace()) {
            self.at += 1;
        }
    }

    fn peek(&mut self) -> u8 {
        self.space();
        self.text.get(self.at).copied().unwrap_or(0)
    }

    fn quoted(&mut self, quote: u8) {
        self.at += 1;
        while self.at < self.text.len() && self.text[self.at] != quote {
            self.at += if self.text[self.at] == b'\\' { 2 } else { 1 };
        }
        self.at += 1;
    }

    /// A number or a name with its generic arguments.
    fn word(&mut self) {
        let mut angle = 0;
        while let Some(&c) = self.text.get(self.at) {
            match c {
                b'<' => angle += 1,
                b'>' => angle -= 1,
                _ if angle > 0 => {}
                b':' if self.text.get(self.at + 1) == Some(&b':') => self.at += 1,
                b',' | b':' | b'(' | b')' | b'[' | b']' | b'{' | b'}' => break,
                c if c.is_ascii_whitespace() => break,
                _ => {}
            }
            self.at += 1;
        }
    }

    fn push(&mut self, kind: Kind, text: (usize, usize), children: Vec<(Label, Id)>) -> Id {
        let start = self.children.len() as u32;
        self.children.extend(children);
        let range = (start, self.children.len() as u32);
        self.nodes.push(Node { kind, text: (text.0 as u32, text.1 as u32), children: range });
        self.nodes.len() as Id - 1
    }

    fn items(&mut self, close: u8, name: (usize, usize)) -> Result<Id, String> {
        self.at += 1;
        let mut kind = match close {
            b')' => Kind::Tuple,
            b']' => Kind::List,
            _ => Kind::Set,
        };
        let mut children = Vec::new();
        while self.peek() != close {
            if self.at >= self.text.len() {
                return Err("the dump ends inside a value".into());
            }
            let value = self.value()?;
            if close == b'}' && self.peek() == b':' {
                self.at += 1;
                kind = Kind::Map;
                let key = value;
                let value = self.value()?;
                children.push((Label::Key(key), value));
            } else {
                children.push((Label::None, value));
            }
            if self.peek() == b',' {
                self.at += 1;
            }
        }
        self.at += 1;
        Ok(self.push(kind, name, children))
    }

    fn fields(&mut self, name: (usize, usize)) -> Result<Id, String> {
        self.at += 1;
        let mut children = Vec::new();
        while self.peek() != b'}' {
            let start = self.at;
            self.word();
            let end = self.at;
            if end == start {
                return Err(format!("no field name at byte {start}"));
            }
            // `..`: fields left out
            if self.peek() == b':' {
                self.at += 1;
                let value = self.value()?;
                children.push((Label::Field(start as u32, end as u32), value));
            }
            if self.peek() == b',' {
                self.at += 1;
            }
        }
        self.at += 1;
        Ok(self.push(Kind::Struct, name, children))
    }

    fn value(&mut self) -> Result<Id, String> {
        let first = self.peek();
        let start = self.at;
        match first {
            b'"' | b'\'' => {
                self.quoted(first);
                return Ok(self.push(Kind::Leaf, (start, self.at), Vec::new()));
            }
            b'(' => return self.items(b')', (start, start)),
            b'[' => return self.items(b']', (start, start)),
            b'{' => return self.items(b'}', (start, start)),
            _ => {}
        }
        self.word();
        let name = (start, self.at);
        if name.0 == name.1 {
            return Err(format!("no value at byte {start}"));
        }
        if self.text.get(self.at) == Some(&b'(') {
            return self.items(b')', name);
        }
        if self.text.get(self.at) == Some(&b' ') && self.text.get(self.at + 1) == Some(&b'{') {
            self.at += 1;
            return self.fields(name);
        }
        Ok(self.push(Kind::Leaf, name, Vec::new()))
    }
}

/// The lowest number an issued handle can have (`ee_data::keys`: the kind stands above bit 48).
const HANDLES: u64 = 1 << 48;

impl<'a> Dump<'a> {
    fn parse(text: &'a str) -> Result<Self, String> {
        if u32::try_from(text.len()).is_err() {
            return Err("a dump over 4 GB".into());
        }
        let mut parser = Parser { text: text.as_bytes(), at: 0, nodes: Vec::new(), children: Vec::new() };
        let root = parser.value()?;
        let Parser { nodes, children, .. } = parser;
        let mut dump =
            Self { text, nodes, children, root, slots: HashMap::new(), handles: HashMap::new(), tables: Vec::new() };
        for id in 0..dump.nodes.len() as Id {
            dump.register(id);
        }
        Ok(dump)
    }

    fn text(&self, id: Id) -> &'a str {
        let (from, to) = self.nodes[id as usize].text;
        &self.text[from as usize..to as usize]
    }

    fn children(&self, id: Id) -> &[(Label, Id)] {
        let (from, to) = self.nodes[id as usize].children;
        &self.children[from as usize..to as usize]
    }

    fn kind(&self, id: Id) -> Kind {
        self.nodes[id as usize].kind
    }

    fn field(&self, id: Id, name: &str) -> Option<Id> {
        self.children(id).iter().find_map(|&(label, value)| match label {
            Label::Field(from, to) if &self.text[from as usize..to as usize] == name => Some(value),
            _ => None,
        })
    }

    fn number<T: std::str::FromStr>(&self, id: Id) -> Option<T> {
        self.text(id).parse().ok()
    }

    fn inner(&self, id: Id) -> Option<Id> {
        match self.children(id) {
            &[(_, only)] if self.kind(id) == Kind::Tuple => Some(only),
            _ => None,
        }
    }

    /// Whether the node is a table whose records only their keys name.
    fn is_table(&self, id: Id) -> bool {
        match self.text(id) {
            "Arena" => true,
            "HandleMap" => self.inner(id).is_some_and(|map| match self.children(map).first() {
                Some(&(Label::Key(key), _)) => self.number::<u64>(key).is_some_and(|n| n >= HANDLES),
                _ => true,
            }),
            _ => false,
        }
    }

    fn register(&mut self, id: Id) {
        match self.text(id) {
            "Arena" => {
                let Some(slots) = self.field(id, "slots") else { return };
                let Some(key) = self.field(id, "_key").map(|key| self.text(key)) else { return };
                let name = key.rsplit("::").next().unwrap_or(key).trim_end_matches('>');
                for (index, (_, slot)) in self.children(slots).to_vec().into_iter().enumerate() {
                    let value = self.field(slot, "value").and_then(|value| self.inner(value));
                    let gen = self.field(slot, "gen").and_then(|gen| self.number(gen));
                    if let Some((value, gen)) = value.zip(gen) {
                        self.slots.insert((name, index as u32, gen), value);
                        self.tables.push((name, value));
                    }
                }
            }
            "HandleMap" if self.is_table(id) => {
                let Some(map) = self.inner(id) else { return };
                for (label, value) in self.children(map).to_vec() {
                    if let Label::Key(key) = label {
                        if let Some(handle) = self.number(key) {
                            self.handles.insert(handle, value);
                            self.tables.push(("HandleMap", value));
                        }
                    }
                }
            }
            _ if self.kind(id) == Kind::Struct => {
                // a record that keeps its own handle
                let own = self.field(id, "key").and_then(|key| self.inner(key)).and_then(|key| self.inner(key));
                if let Some(handle) = own.and_then(|key| self.number::<u64>(key)).filter(|&n| n >= HANDLES) {
                    self.handles.insert(handle, id);
                }
            }
            _ => {}
        }
    }

    /// `None`: not a key. `Some(None)`: a key of no live record.
    fn key(&self, id: Id) -> Option<Option<Id>> {
        match self.kind(id) {
            Kind::Struct if self.children(id).len() == 2 => {
                let index = self.number(self.field(id, "index")?)?;
                let gen = self.number(self.field(id, "gen")?)?;
                Some(self.slots.get(&(self.text(id), index, gen)).copied())
            }
            Kind::Leaf => {
                let text = self.text(id);
                if text.len() < 15 || !text.as_bytes()[0].is_ascii_digit() {
                    return None;
                }
                let number: u64 = text.parse().ok()?;
                (number >= HANDLES && number >> 48 < 64).then(|| self.handles.get(&number).copied())
            }
            _ => None,
        }
    }

    fn short(&self, id: Id) -> String {
        let mut out = String::new();
        self.print(id, &mut out);
        out
    }

    fn print(&self, id: Id, out: &mut String) {
        if out.len() > 90 {
            return;
        }
        out.push_str(self.text(id));
        let (open, close) = match self.kind(id) {
            Kind::Leaf => return,
            Kind::Struct => (" {", "}"),
            Kind::Tuple => ("(", ")"),
            Kind::List => ("[", "]"),
            Kind::Map | Kind::Set => ("{", "}"),
        };
        out.push_str(open);
        for (i, &(label, value)) in self.children(id).iter().enumerate() {
            if out.len() > 90 {
                out.push_str("..");
                break;
            }
            if i > 0 {
                out.push(',');
            }
            match label {
                Label::None => {}
                Label::Field(from, to) => {
                    let _ = write!(out, "{}:", &self.text[from as usize..to as usize]);
                }
                Label::Key(key) => {
                    self.print(key, out);
                    out.push(':');
                }
            }
            self.print(value, out);
        }
        out.push_str(close);
    }

    /// A unit record's saved id.
    fn unit_id(&self, id: Id) -> Option<u32> {
        let unit = self.field(id, "unit").filter(|&unit| self.field(unit, "rts").is_some()).unwrap_or(id);
        let rts = self.field(unit, "rts")?;
        // (the C++ name, in dumps from before the fields got Rust's)
        self.number(self.field(rts, "unit_id").or_else(|| self.field(rts, "mUnitID"))?)
    }
}

/// A difference's path without its indices -> how often, and the first examples.
type Report = BTreeMap<String, (usize, Vec<String>)>;

struct Diff<'a> {
    a: Dump<'a>,
    b: Dump<'a>,
    skip: HashSet<&'a str>,
    pairs: HashMap<Id, Id>,
    back: HashMap<Id, Id>,
    /// the record's kind and a name for the examples
    work: Vec<(Id, Id, String, String)>,
    /// maps from records: compared when every record has its partner
    late: Vec<(Id, Id, String, String)>,
    report: Report,
    examples: usize,
}

impl Diff<'_> {
    fn note(&mut self, path: &str, who: &str, what: impl FnOnce() -> String) {
        let entry = self.report.entry(path.to_owned()).or_default();
        entry.0 += 1;
        if entry.1.len() < self.examples {
            entry.1.push(format!("{who}: {}", what()));
        }
    }

    fn pair(&mut self, a: Id, b: Id, path: &str, who: &str) {
        match (self.pairs.get(&a).copied(), self.back.get(&b).copied()) {
            (None, None) => {
                self.pairs.insert(a, b);
                self.back.insert(b, a);
                let name = match self.a.unit_id(a) {
                    Some(unit) => format!("unit {unit}"),
                    None => format!("{who}>{}", path.rsplit('.').next().unwrap_or(path)),
                };
                let kind = self.a.text(a);
                let kind = if kind.is_empty() { path } else { kind }.to_owned();
                self.work.push((a, b, kind, name));
            }
            (Some(partner), _) if partner == b => {}
            _ => {
                let (x, y) = (self.name(true, a), self.name(false, b));
                self.note(path, who, || format!("names another record: {x} | {y}"));
            }
        }
    }

    fn name(&self, first: bool, id: Id) -> String {
        let dump = if first { &self.a } else { &self.b };
        dump.unit_id(id).map_or_else(|| dump.short(id), |unit| format!("unit {unit}"))
    }

    fn compare(&mut self, a: Id, b: Id, path: &str, who: &str) {
        match (self.a.key(a), self.b.key(b)) {
            (Some(Some(x)), Some(Some(y))) => return self.pair(x, y, path, who),
            (Some(None), Some(None)) => return,
            (Some(x), Some(y)) => {
                let live = |x: Option<Id>| if x.is_some() { "live" } else { "stale" };
                let name = x.map_or_else(String::new, |x| self.name(true, x));
                let other = y.map_or_else(String::new, |y| self.name(false, y));
                return self.note(path, who, || format!("{} {name} | {} {other}", live(x), live(y)));
            }
            _ => {}
        }
        let (kind, text) = (self.a.kind(a), self.a.text(a));
        if kind == Kind::Leaf && self.b.kind(b) == Kind::Leaf {
            let other = self.b.text(b);
            // addresses of functions
            if text != other && !(text.starts_with("0x") && other.starts_with("0x")) {
                self.note(path, who, || format!("{text} | {other}"));
            }
            return;
        }
        if text != self.b.text(b) || (kind != self.b.kind(b) && kind != Kind::Set && kind != Kind::Map) {
            let (x, y) = (self.a.short(a), self.b.short(b));
            return self.note(path, who, || format!("{x} | {y}"));
        }
        if self.a.is_table(a) && self.b.is_table(b) {
            return;
        }
        let (x, y) = (self.a.children(a).to_vec(), self.b.children(b).to_vec());
        match kind {
            Kind::Struct => {
                for &(label, value) in &x {
                    let Label::Field(from, to) = label else { continue };
                    let name = &self.a.text[from as usize..to as usize];
                    if self.skip.contains(name) {
                        continue;
                    }
                    if let Some(other) = self.b.field(b, name) {
                        self.compare(value, other, &format!("{path}.{name}"), who);
                    }
                }
            }
            Kind::Map | Kind::Set => {
                let key = |dump: &Dump, (label, value): (Label, Id)| match label {
                    Label::Key(key) => dump.key(key).is_some(),
                    _ => dump.key(value).is_some(),
                };
                if x.first().is_some_and(|&c| key(&self.a, c)) || y.first().is_some_and(|&c| key(&self.b, c)) {
                    self.late.push((a, b, path.to_owned(), who.to_owned()));
                } else {
                    self.entries(a, b, path, who);
                }
            }
            _ => {
                if x.len() != y.len() {
                    self.note(&format!("{path}.len"), who, || format!("{} | {}", x.len(), y.len()));
                }
                let single = kind == Kind::Tuple;
                for (i, (&(_, p), &(_, q))) in x.iter().zip(&y).enumerate() {
                    if single {
                        self.compare(p, q, path, who);
                    } else {
                        self.compare(p, q, &format!("{path}[]"), &format!("{who}[{i}]"));
                    }
                }
            }
        }
    }

    /// A map or a set by its keys; a record's key by its partner.
    fn entries(&mut self, a: Id, b: Id, path: &str, who: &str) {
        let (x, y) = (self.a.children(a).to_vec(), self.b.children(b).to_vec());
        let name = |dump: &Dump, (label, value): (Label, Id), partner: &HashMap<Id, Id>, map: bool| {
            let key = if let Label::Key(key) = label { key } else { value };
            match dump.key(key) {
                Some(Some(record)) if map => match partner.get(&record) {
                    Some(partner) => format!("#{partner}"),
                    None => format!("unpaired {}", dump.unit_id(record).map_or(dump.short(record), |u| u.to_string())),
                },
                Some(Some(record)) => format!("#{record}"),
                Some(None) => "a stale key".to_owned(),
                None => dump.full(key),
            }
        };
        let mut others: HashMap<String, Id> =
            y.iter().map(|&entry| (name(&self.b, entry, &self.pairs, false), entry.1)).collect();
        for entry in x {
            let key = name(&self.a, entry, &self.pairs, true);
            match others.remove(&key) {
                Some(other) if matches!(entry.0, Label::Key(_)) => {
                    self.compare(entry.1, other, &format!("{path}{{}}"), &format!("{who}{{{key}}}"));
                }
                Some(_) => {}
                None => {
                    let value = self.a.short(entry.1);
                    self.note(&format!("{path}{{}}"), who, || format!("only the first has {key}: {value}"));
                }
            }
        }
        let mut rest: Vec<_> = others.into_iter().collect();
        rest.sort();
        for (key, value) in rest {
            let value = self.b.short(value);
            self.note(&format!("{path}{{}}"), who, || format!("only the second has {key}: {value}"));
        }
    }

    fn run(&mut self) {
        let units = |dump: &Dump| {
            let mut out: BTreeMap<u32, Vec<Id>> = BTreeMap::new();
            for &(table, record) in &dump.tables {
                if let Some(unit) = (table == "UnitId").then_some(record).and_then(|record| dump.unit_id(record)) {
                    out.entry(unit).or_default().push(record);
                }
            }
            out
        };
        let (first, second) = (units(&self.a), units(&self.b));
        for (unit, records) in &first {
            match (records.as_slice(), second.get(unit).map(Vec::as_slice)) {
                (&[a], Some(&[b])) => self.pair(a, b, "Unit", "World"),
                (_, None) => self.note("units", "World", || format!("only the first has unit {unit}")),
                _ => self.note("units", "World", || format!("several records of unit {unit}")),
            }
        }
        for unit in second.keys().filter(|unit| !first.contains_key(unit)) {
            self.note("units", "World", || format!("only the second has unit {unit}"));
        }
        self.compare(self.a.root, self.b.root, "World", "World");
        loop {
            while let Some((a, b, path, who)) = self.work.pop() {
                self.compare(a, b, &path, &who);
            }
            let Some((a, b, path, who)) = self.late.pop() else { break };
            self.entries(a, b, &path, &who);
        }
        for first in [true, false] {
            let (dump, paired) = if first {
                (&self.a, self.pairs.keys().collect::<HashSet<_>>())
            } else {
                (&self.b, self.back.keys().collect())
            };
            let mut left: BTreeMap<&str, Vec<String>> = BTreeMap::new();
            for (table, record) in dump.tables.iter().filter(|(_, record)| !paired.contains(record)) {
                let table = if *table == "HandleMap" { dump.text(*record) } else { table };
                left.entry(table).or_default().push(dump.short(*record));
            }
            let which = if first { "first" } else { "second" };
            let entries: Vec<_> = left
                .into_iter()
                .map(|(table, records)| (format!("unpaired {table} of the {which}"), records))
                .collect();
            for (path, records) in entries {
                let count = records.len();
                self.report.insert(path, (count, records.into_iter().take(self.examples).collect()));
            }
        }
    }
}

impl Dump<'_> {
    fn full(&self, id: Id) -> String {
        if self.kind(id) == Kind::Leaf {
            return self.text(id).to_owned();
        }
        let inner: Vec<_> = self.children(id).iter().map(|&(_, value)| self.full(value)).collect();
        format!("{}({})", self.text(id), inner.join(","))
    }
}

/// The two dumps' differences.
fn compare(a: &str, b: &str, skip: &[&str], examples: usize) -> Result<Report, String> {
    // Both parse on their own; a World's dump is around a hundred megabytes.
    let (a, b) = std::thread::scope(|scope| {
        let other = scope.spawn(|| Dump::parse(b));
        (Dump::parse(a), other.join().expect("the second dump's parser"))
    });
    let mut diff = Diff {
        a: a.map_err(|e| format!("the first dump: {e}"))?,
        b: b.map_err(|e| format!("the second dump: {e}"))?,
        skip: skip.iter().copied().collect(),
        pairs: HashMap::new(),
        back: HashMap::new(),
        work: Vec::new(),
        late: Vec::new(),
        report: Report::new(),
        examples,
    };
    diff.run();
    Ok(diff.report)
}

pub fn run(args: &[&str]) -> Result<bool, String> {
    let (mut files, mut skip, mut examples) = (Vec::new(), Vec::new(), 3);
    let mut args = args.iter();
    while let Some(&arg) = args.next() {
        let mut value = || args.next().copied().ok_or(format!("{arg} needs a value"));
        match arg {
            "--skip" => skip.extend(value()?.split(',')),
            "--examples" => examples = value()?.parse().map_err(|_| "--examples needs a number")?,
            file => files.push(file),
        }
    }
    let &[a, b] = files.as_slice() else {
        return Err("usage: xtask world-diff A.world B.world [--skip FIELD,...] [--examples N]".into());
    };
    let read = |path: &str| std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"));
    let report = compare(&read(a)?, &read(b)?, &skip, examples)?;
    for (path, (count, examples)) in &report {
        println!("{path}  x{count}");
        for example in examples {
            println!("    {example}");
        }
    }
    println!("world-diff: {} fields differ", report.len());
    Ok(report.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths(a: &str, b: &str) -> Vec<String> {
        compare(a, b, &["skipped"], 3).unwrap().into_keys().collect()
    }

    fn world(units: &[(u32, u32, i32, u32)], first: u32) -> String {
        // slot by slot: unit id, generation, hit points, the slot of its target
        let slots: Vec<_> = units
            .iter()
            .map(|(id, gen, hp, target)| {
                let gen_of = units[*target as usize].1;
                let handle = (15u64 << 48) + u64::from(*id) * 7 + u64::from(*gen);
                format!(
                    "Slot {{ gen: {gen}, value: Some(Unit {{ rts: Rts {{ mUnitID: {id} }}, hp: {hp}, \
                     key: Some(UnitHandle({handle})), target: Some(UnitId {{ index: {target}, gen: {gen_of} }}) }}) }}"
                )
            })
            .collect();
        format!(
            "World {{ units: Arena {{ slots: [{}], free: [], len: 2, _key: PhantomData<ee_sim::ids::UnitId> }}, \
             first: UnitId {{ index: {first}, gen: {} }}, name: \"a, }} \\\" b\", skipped: {first}, x: -1.5e-7 }}",
            slots.join(", "),
            units[first as usize].1
        )
    }

    #[test]
    fn records_are_paired_by_what_names_them_not_by_their_slots() {
        let saved = world(&[(100, 4, 9, 1), (200, 1, 8, 0)], 0);
        assert!(paths(&saved, &world(&[(200, 1, 8, 1), (100, 1, 9, 0)], 1)).is_empty());
        assert_eq!(paths(&saved, &world(&[(200, 1, 7, 1), (100, 1, 9, 0)], 1)), ["Unit.hp"]);
        assert_eq!(paths(&saved, &world(&[(200, 1, 8, 1), (100, 1, 9, 1)], 1)), ["Unit.target"]);
        assert_eq!(paths(&saved, &world(&[(200, 1, 8, 1), (100, 1, 9, 0)], 0)), ["World.first"]);
    }

    #[test]
    fn maps_are_compared_by_key_and_lists_by_place() {
        assert!(paths("W { m: {1: A(2), 3: B}, l: [1, 2] }", "W { m: {3: B, 1: A(2)}, l: [1, 2] }").is_empty());
        assert_eq!(paths("W { m: {1: A(2)}, l: [1, 2] }", "W { m: {1: A(3)}, l: [2, 1] }"), ["World.l[]", "World.m{}"]);
        assert_eq!(paths("W { l: [1] }", "W { l: [] }"), ["World.l.len"]);
        assert_eq!(paths("W { s: {1, 2} }", "W { s: {} }"), ["World.s{}"]);
        assert!(Dump::parse("W { l: [1, ").is_err());
    }
}
