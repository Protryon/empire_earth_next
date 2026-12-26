//! The db tables' text compiler: every table's text compiled into the binary db file bytes the loaders read, resolving
//! the references between tables by id (tools/eedata tables.Content; the C++ `EEDataText.cpp` before it). The single
//! place where tables meet: a later mod layer feeds it merged entries instead of files.
//!
//! Allocation budget (the game starts under the Windows debug heap in every harness session, where an allocation
//! costs tens of microseconds): a parsed text shares its source (scalars and keys are slices of it), a record is held
//! as its list and index, the places in messages ("dbobjects line 120") are written only when a message is, and the
//! per-row work allocates only what the output keeps (PORT_LEARNINGS "R2 performance").

use crate::msg;
use crate::msg::{At, Part};
use crate::node::{present, Bytes, Kind, Node};
use crate::rules::Overrides;
use crate::spec::{find_table, table, Container, Field, Ref, Table, Type};
use crate::text::{
    self, elems, number, parse_csv, parse_int, parse_yaml_shared, scalar_text, text_value, text_value_into, Failure,
    Getter, Res,
};
use crate::{fail, generated::specs_gen::FORMAT_VERSION};
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

/// A table's or rules document's text, by name; None when there is no such text.
pub type Reader = Box<dyn FnMut(&str) -> Option<Vec<u8>> + Send>;

/// A listed record: its position (the row's key, or its slot in an epoch block), its mapping (item `at` of the list
/// `list`) and line.
#[derive(Clone)]
struct Placed {
    pos: i64,
    list: Arc<Node>,
    at: usize,
    line: i64,
}

impl Placed {
    fn map(&self) -> &Node {
        &self.list.items[self.at]
    }
}

/// One epoch of the tech tree: the dbtechtree.csv techs placed in its block's slots (its epochs.yaml entry is item k
/// of `Layout::epochs`).
struct EpochBlock {
    line: i64,
    slots: i64,
    nodes: Vec<Placed>,
}

/// epochs.yaml's records (a list, or empty) and the blocks placed from them.
struct Layout {
    epochs: Arc<Node>,
    blocks: Vec<EpochBlock>,
}

impl Layout {
    fn epoch(&self, k: usize) -> &Node {
        &self.epochs.items[k]
    }
}

/// A table's text, parsed once: its records list and the records placed at their positions (dbtechtree and epochs:
/// placed together).
struct Doc {
    records: Option<Arc<Node>>,
    total: i64,
    rows: Vec<Placed>,
}

/// The ids of a table: id -> key, and which keys are listed (both maps share the parsed scalar).
#[derive(Default)]
pub struct Index {
    pub keys: HashMap<Bytes, i64>,
    pub ids: BTreeMap<i64, Bytes>,
}

/// A built row: its record is `recs[rec..rec + size]` of the table's record buffer (one buffer for every row).
#[derive(Clone, Default)]
struct Row {
    rec: usize,
    lead: Vec<Vec<u8>>,
    list: Vec<u32>,
    filled: bool, // the C++ mHole, inverted: an unlisted row writes the table's hole record
}

impl Field {
    /// The compiled layout fixes each field's position and width. Restrict
    /// writes to that field, even with more records in the same buffer.
    fn bytes_mut(self, record: &mut [u8]) -> &mut [u8] {
        let start = usize::from(self.offset);
        let len = self.ty.size() * usize::from(self.count);
        &mut record[start..start + len]
    }
    fn elements_mut(self, record: &mut [u8]) -> std::slice::ChunksExactMut<'_, u8> {
        self.bytes_mut(record).chunks_exact_mut(self.ty.size())
    }
}

/// Narrow integer fields keep the low bytes. Floating point values arrive
/// as bits and must survive without a conversion.
fn put_scalar(dst: &mut [u8], bits: u32) {
    dst.copy_from_slice(&bits.to_le_bytes()[..dst.len()]);
}

fn put_pair(dst: &mut [u8], value: u32, bonus: u32) {
    let (first, second) = dst.split_at_mut(Type::F32.size());
    first.copy_from_slice(&value.to_le_bytes());
    second.copy_from_slice(&bonus.to_le_bytes());
}

fn put32(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}

/// The most rows a table's text may leave out (its row count, or a row number, past the rows it lists). Each one takes
/// a whole record and nothing in the text, so a short text could ask for gigabytes. The game's own tables leave out up
/// to about 3,700 (dbtechtree); a row that is listed does not count.
const MAX_UNLISTED: i64 = 1 << 16;

fn new_record(bytes: Option<&'static [u8]>, size: usize) -> Vec<u8> {
    match bytes {
        Some(b) => b.to_vec(),
        None => vec![0; size],
    }
}

/// Room for `more` bytes, or the table's failure (`Content::row_slots`' words): the size follows the row count the
/// text claims.
fn reserve(buffer: &mut Vec<u8>, more: usize, table: &str) -> Res<()> {
    if buffer.try_reserve(more).is_err() {
        fail!(table, ": bad allocation");
    }
    Ok(())
}

/// A new record (the base bytes, or zeros) appended to `recs` -> its offset there.
fn push_record(recs: &mut Vec<u8>, bytes: Option<&'static [u8]>, size: usize) -> usize {
    let at = recs.len();
    match bytes {
        Some(b) => recs.extend_from_slice(b),
        None => recs.resize(at + size, 0),
    }
    at
}

/// "A|B[n]" -> A, B, n (B empty for "A[n]"; n 0 for a single string).
pub fn lead_spec(spec: &str) -> (&str, &str, usize) {
    let bar = spec.find('|');
    let br = spec.find('[');
    let n = match br {
        Some(b) => spec[b + 1..].trim_end_matches(']').parse().unwrap_or(0),
        None => 0,
    };
    let a = &spec[..bar.or(br).unwrap_or(spec.len())];
    let b = match bar {
        Some(x) => &spec[x + 1..br.unwrap_or(spec.len())],
        None => "",
    };
    (a, b, n)
}

fn lead_count(t: &Table) -> usize {
    let mut total = 0;
    for s in t.lead {
        let (_, b, n) = lead_spec(s);
        total += if n == 0 {
            1
        } else if b.is_empty() {
            n
        } else {
            2 * n
        };
    }
    total
}

fn build_lead(t: &Table, g: &mut Getter) -> Res<Vec<Vec<u8>>> {
    let mut out = Vec::with_capacity(lead_count(t));
    let w = g.where_;
    for s in t.lead {
        let (a, b, n) = lead_spec(s);
        if n == 0 {
            let v = g.get(a);
            out.push(text_value(v, w, a)?);
        } else if b.is_empty() {
            let v = g.get(a);
            let e = elems(v, n, w, a)?;
            for item in e.iter().take(n) {
                out.push(text_value(item, w, a)?);
            }
        } else {
            let va = g.get(a);
            let ea = elems(va, n, w, a)?;
            let vb = g.get(b);
            let eb = elems(vb, n, w, b)?;
            for k in 0..n {
                out.push(text_value(ea.get(k), w, a)?);
                out.push(text_value(eb.get(k), w, b)?);
            }
        }
    }
    Ok(out)
}

/// CSV columns the exporter can write for a table (tables.csv_columns; dbtechtree's `epoch` first). The trailing
/// list's columns, `name[k]` for any k, are not listed: `known_column` takes them.
fn csv_columns(t: &Table) -> Vec<Vec<u8>> {
    let mut cols: Vec<Vec<u8>> = Vec::new();
    if t.container == Container::Techtree {
        cols.push(b"epoch".to_vec());
    }
    cols.extend([b"row".to_vec(), b"id".to_vec()]);
    for s in t.lead {
        let (a, b, n) = lead_spec(s);
        if n == 0 {
            cols.push(a.as_bytes().to_vec());
        }
        for k in 0..n {
            cols.push(format!("{a}[{k}]").into_bytes());
        }
        if !b.is_empty() {
            for k in 0..n {
                cols.push(format!("{b}[{k}]").into_bytes());
            }
        }
    }
    for f in t.record.fields {
        if t.epoch_flags == Some(f.name) || t.levels_field == Some(f.name) {
            continue; // epochs.yaml's lists; the attribute-keyed levels
        }
        if f.ty == Type::Str || f.count == 1 {
            cols.push(f.name.as_bytes().to_vec());
        } else if f.ty == Type::PairF32 {
            for k in 0..f.count {
                for j in 0..2 {
                    cols.push(format!("{}[{k}][{j}]", f.name).into_bytes());
                }
            }
        } else {
            for k in 0..f.count {
                cols.push(format!("{}[{k}]", f.name).into_bytes());
            }
        }
    }
    cols
}

/// A CSV column name -> base and indices ("damage[3]" -> damage, {3}).
fn split_column(c: &[u8]) -> Option<(&[u8], Vec<usize>)> {
    let first = c.iter().position(|&x| x == b'[');
    let base = &c[..first.unwrap_or(c.len())];
    if base.is_empty() || base.contains(&b']') {
        return None;
    }
    let mut idx = Vec::new();
    let mut b = first;
    while let Some(start) = b {
        if start >= c.len() {
            break;
        }
        let e = c[start..].iter().position(|&x| x == b']')?;
        let e = start + e;
        if c[start] != b'[' || e == start + 1 {
            return None;
        }
        let digits = &c[start + 1..e];
        if !digits.iter().all(u8::is_ascii_digit) {
            return None;
        }
        // strtoul (32-bit unsigned long on Windows): wraps rather than fails on the huge numbers no spec has
        let mut v: u64 = 0;
        for d in digits {
            v = v.saturating_mul(10).saturating_add((d - b'0') as u64);
        }
        idx.push(v.min(u32::MAX as u64) as usize);
        b = if e + 1 < c.len() { Some(e + 1) } else { None };
    }
    Some((base, idx))
}

/// A header column the table has: one of `known` (csv_columns), or the trailing list's `name[k]`.
fn known_column(t: &Table, known: &[Vec<u8>], c: &Bytes) -> Option<(Bytes, Vec<usize>)> {
    let split = split_column(c)?;
    let listed = t.list_name.is_some_and(|l| split.0 == l.as_bytes() && split.1.len() == 1);
    if listed || known.iter().any(|k| k == c) {
        Some((c.slice(..split.0.len()), split.1))
    } else {
        None
    }
}

/// The CSV rows -> the records list: each row the same mapping the YAML side gives (arrays as lists with null gaps;
/// an empty cell is no value), its keys in the order of their first column. `bases` and `idx`: each column's key
/// and indices.
fn csv_records(bases: &[Bytes], idx: &[Vec<usize>], rows: Vec<Vec<Bytes>>, lines: &[i64]) -> Node {
    // each column's key slot: the keys in the order of their first column
    let mut keys: Vec<Bytes> = Vec::new();
    let slot_of: Vec<usize> = bases
        .iter()
        .map(|b| match keys.iter().position(|k| k == b) {
            Some(p) => p,
            None => {
                keys.push(b.clone());
                keys.len() - 1
            }
        })
        .collect();
    let mut list = Node::collection(Kind::List, 0);
    list.items.reserve_exact(rows.len());
    let mut slots: Vec<Node> = Vec::new();
    for (cells, &line) in rows.into_iter().zip(lines) {
        slots.clear();
        slots.resize_with(keys.len(), Node::default);
        for (c, cell) in cells.into_iter().enumerate() {
            if cell.is_empty() {
                continue;
            }
            // the path down the indices, made a list at each step
            let mut slot: &mut Node = &mut slots[slot_of[c]];
            for &i in &idx[c] {
                slot.kind = Kind::List;
                if slot.items.len() <= i {
                    slot.items.resize_with(i + 1, Node::default);
                }
                slot = &mut slot.items[i];
            }
            *slot = Node::scalar(cell, true, line);
        }
        // Adjacent records often have the same populated columns. Share their
        // key array only when the entire ordered set matches.
        let present = slots.iter().zip(&keys).filter_map(|(n, k)| (n.kind != Kind::Null).then_some(k));
        let mut m = Node::collection(Kind::Map, line);
        m.keys = match list.items.last() {
            Some(prev) if prev.keys.iter().eq(present.clone()) => prev.keys.clone(),
            _ => present.cloned().collect(),
        };
        m.items.reserve_exact(m.keys.len());
        m.items.extend(slots.drain(..).filter(|n| n.kind != Kind::Null));
        list.items.push(m);
    }
    list
}

/// The records `ats` of a list -> positions in file order: an explicit row must be after the previous explicit one, a
/// record without one takes the next free position above every explicit row and the count (new rows go above).
fn place_list<W: Part + ?Sized>(
    list: &Arc<Node>,
    ats: &[usize],
    lines: &[i64],
    total: i64,
    where_: &W,
) -> Res<Vec<Placed>> {
    let mut rows: Vec<Option<i64>> = vec![None; ats.len()];
    let mut next = 0i64;
    for (k, ((&at, &line), row)) in ats.iter().zip(lines).zip(&mut rows).enumerate() {
        let m = &list.items[at];
        if m.kind != Kind::Map {
            fail!(where_, " item ", k as i64, ": not a mapping");
        }
        let Some(v) = m.find(b"row") else { continue };
        if v.is_missing() {
            continue;
        }
        if v.kind != Kind::Scalar {
            fail!(where_, " line ", line, ": row: not a number");
        }
        let pos = parse_int(&v.text, Type::S32)
            .map_err(|e| Failure::new(msg!(where_, " line ", line, ": row: ", &e.text)))?;
        if pos < next {
            fail!(where_, " line ", line, ": row ", pos, " is not after the previous row (", next - 1, ")");
        }
        *row = Some(pos);
        next = pos + 1;
    }
    let mut free = total.max(next);
    let mut out = Vec::with_capacity(ats.len());
    for ((&at, &line), row) in ats.iter().zip(lines).zip(rows) {
        let pos = row.unwrap_or_else(|| {
            free += 1;
            free - 1
        });
        out.push(Placed { pos, list: list.clone(), at, line });
    }
    Ok(out)
}

fn place_records(records: Option<&Arc<Node>>, total: i64, where_: &[u8], lines: Option<&[i64]>) -> Res<Vec<Placed>> {
    let Some(records) = records else { return Ok(Vec::new()) };
    if records.kind != Kind::List {
        fail!(where_, ": must be a list");
    }
    let item_lines: Vec<i64> =
        records.items.iter().enumerate().map(|(k, item)| lines.map_or(item.line, |l| l[k])).collect();
    let ats: Vec<usize> = (0..records.items.len()).collect();
    place_list(records, &ats, &item_lines, total, where_)
}

fn head_int<W: Part + ?Sized>(v: &Node, what: &str, where_: &W) -> Res<i64> {
    if v.kind != Kind::Scalar {
        fail!(where_, ": ", what, ": not a number");
    }
    let n = parse_int(&v.text, Type::U32).map_err(|e| Failure::new(msg!(where_, ": ", what, ": ", &e.text)))?;
    // (long)(uint32_t)ParseInt: a u32 kept whole here (the C++ wraps past 2^31 on 32-bit long; such row counts fail
    // at the allocation there, and at the row count check of build below)
    Ok(n)
}

/// A mapping's "records" value taken out of it (the document is not needed after its head is read).
fn take_records(doc: &mut Node) -> Option<Node> {
    let i = doc.keys.iter().position(|k| k.as_ref() == b"records")?;
    Some(std::mem::take(&mut doc.items[i]))
}

fn parse_doc(t: &Table, text_bytes: Vec<u8>) -> Res<Doc> {
    let name = t.name;
    let head: [Option<Node>; 3];
    const HEAD: [&[u8]; 3] = [b"eedata", b"format", b"rows"];
    let mut csv_lines: Vec<i64> = Vec::new();
    let mut doc = Node::default();
    let mut csv_list = Node::collection(Kind::List, 0);
    if t.yaml {
        doc = parse_yaml_shared(&Bytes::from(text_bytes))?;
        if doc.kind != Kind::Map {
            fail!(name, ": the document is not a mapping");
        }
        for k in doc.keys.iter() {
            let ok = matches!(k.as_ref(), b"records" | b"epochs") || HEAD.contains(&k.as_ref());
            if !ok {
                fail!(name, ": unknown top-level key ", k);
            }
        }
        head = HEAD.map(|key| doc.find(key).cloned());
    } else {
        let csv = parse_csv(&text_bytes)?;
        // Rows own the decoded buffer. Release the raw file before expanding them into nodes.
        drop(text_bytes);
        for key in csv.directives.keys() {
            if !HEAD.iter().any(|h| key == h) {
                fail!(name, ": unknown directive ", key);
            }
        }
        head = HEAD.map(|key| csv.directives.get(key).map(|v| Node::scalar(v.clone(), true, 0)));
        let known = csv_columns(t);
        let mut bases: Vec<Bytes> = Vec::with_capacity(csv.header.len());
        let mut idx = Vec::with_capacity(csv.header.len());
        for c in &csv.header {
            let Some((b, i)) = known_column(t, &known, c) else {
                fail!(name, ": unknown column ", c);
            };
            bases.push(b);
            idx.push(i);
        }
        // The trailing list may have any number of columns, but a list with a gap is no list (`build_list`): an
        // element past the header's own column count has one, and is refused before the gap is built.
        for (column, (base, path)) in bases.iter().zip(&idx).enumerate() {
            let past = path.first().is_some_and(|&k| k >= csv.header.len());
            if past
                && t.list_name.is_some_and(|l| base == l.as_bytes())
                && csv.rows.iter().any(|cells| !cells[column].is_empty())
            {
                fail!(name, ": column ", &csv.header[column], ": the list has a gap before it");
            }
        }
        csv_list = csv_records(&bases, &idx, csv.rows, &csv.row_lines);
        csv_lines = csv.row_lines;
    }
    if let Some(h) = &head[0] {
        if h.kind == Kind::Scalar && h.text != name.as_bytes() {
            fail!(name, ": the file says it is '", &h.text, "'");
        }
    }
    if let Some(h) = &head[1] {
        if h.kind != Kind::Scalar || h.text != FORMAT_VERSION.to_string().as_bytes() {
            let shown: Vec<u8> = if h.kind == Kind::Scalar { h.text.to_vec() } else { b"?".to_vec() };
            fail!(name, ": format ", shown, ", this loader reads format ", FORMAT_VERSION);
        }
    }
    let total =
        if present(head[2].as_ref()) { head_int(head[2].as_ref().unwrap(), "rows", name.as_bytes())? } else { 0 };
    if t.container == Container::Techtree || t.container == Container::Epochs {
        // placed together with the other text (get_layout)
        for k in doc.keys.iter() {
            if matches!(k.as_ref(), b"epochs" | b"rows") {
                fail!(name, ": unknown top-level key ", k);
            }
        }
        if !t.yaml && head[2].is_some() {
            fail!(name, ": unknown directive rows");
        }
    }
    let records = if t.yaml { take_records(&mut doc).map(Arc::new) } else { Some(Arc::new(csv_list)) };
    if t.container == Container::Techtree || t.container == Container::Epochs {
        if let Some(r) = &records {
            if !r.is_missing() && r.kind != Kind::List {
                fail!(name, ": records must be a list");
            }
            if r.kind == Kind::List && r.items.iter().any(|m| m.kind != Kind::Map) {
                fail!(name, ": records must be a list of mappings");
            }
        }
        return Ok(Doc { records, total, rows: Vec::new() });
    }
    let records = records.filter(|r| !r.is_missing());
    let rows = place_records(records.as_ref(), total, name.as_bytes(), if t.yaml { None } else { Some(&csv_lines) })?;
    Ok(Doc { records, total, rows })
}

/// Every table's parsed text, the ids of each and the references between them.
pub struct Content {
    read: Reader,
    docs: HashMap<&'static str, Arc<Doc>>,
    indexes: HashMap<&'static str, Arc<Index>>,
    layout: Option<Arc<Layout>>,
    attributes: Option<Arc<HashMap<Vec<u8>, i64>>>,
    scratch: Scratch,
    /// The values put into the rules documents (EE-SIM's `--set`); each learns here what became of it.
    pub overrides: Overrides,
}

/// Buffers a row's build reuses from row to row (its place, its key marks, a string field's bytes).
#[derive(Default)]
struct Scratch {
    place: Vec<u8>,
    used: Vec<bool>,
    text: Vec<u8>,
}

impl Content {
    pub fn new(read: Reader) -> Content {
        Content {
            read,
            docs: HashMap::new(),
            indexes: HashMap::new(),
            layout: None,
            attributes: None,
            scratch: Scratch::default(),
            overrides: Overrides::default(),
        }
    }

    /// A text of the data path (a table's, or a rules document's), unparsed.
    pub fn read_text(&mut self, name: &str) -> Option<Vec<u8>> {
        (self.read)(name)
    }

    fn get_doc(&mut self, t: &'static Table) -> Res<Arc<Doc>> {
        if let Some(d) = self.docs.get(t.name) {
            return Ok(d.clone());
        }
        let Some(text) = (self.read)(t.name) else {
            fail!(t.name, ": referenced, but the table has no text form here");
        };
        let d = Arc::new(parse_doc(t, text)?);
        self.docs.insert(t.name, d.clone());
        Ok(d)
    }

    /// A record's key: its position, or its key field (dbtechtree mID).
    fn key<W: Part + ?Sized>(&self, t: &Table, p: &Placed, where_: &W) -> Res<i64> {
        let Some(key_field) = t.key_field else { return Ok(p.pos) };
        let f = t.find_field(key_field).expect("the key field is in the record");
        let v = p.map().find(key_field.as_bytes());
        let bits = number(f.name, f.ty, if present(v) { v } else { None }, where_)?;
        Ok(bits as i32 as i64)
    }

    /// epochs.yaml and dbtechtree.csv placed: every epoch (its position is its key) with its techs in its block.
    fn get_layout(&mut self) -> Res<Arc<Layout>> {
        if let Some(l) = &self.layout {
            return Ok(l.clone());
        }
        let te = table("epochs");
        let tt = table("dbtechtree");
        let de = self.get_doc(te)?;
        let dt = self.get_doc(tt)?;
        let empty = || Arc::new(Node::collection(Kind::List, 0));
        let eps = de.records.clone().filter(|e| e.kind == Kind::List).unwrap_or_else(empty);
        let nodes = dt.records.clone().filter(|n| n.kind == Kind::List).unwrap_or_else(empty);
        let mut index: HashMap<&[u8], usize> = HashMap::new();
        let mut blocks: Vec<EpochBlock> = Vec::with_capacity(eps.items.len());
        for (k, m) in eps.items.iter().enumerate() {
            let where_ = At { what: "epochs", line: m.line };
            if m.find(b"row").is_some() {
                fail!(where_, ": an epoch has no row (its place in the file is its position)");
            }
            let slots = m.find(b"slots");
            let slots = if present(slots) { head_int(slots.unwrap(), "slots", &where_)? } else { 0 };
            let id = m.find(b"id");
            if let Some(id) = id {
                if present(Some(id)) && id.kind == Kind::Scalar && !index.contains_key(&id.text[..]) {
                    index.insert(&id.text[..], k);
                }
            }
            blocks.push(EpochBlock { line: m.line, slots, nodes: Vec::new() });
        }
        let mut groups: Vec<Vec<usize>> = vec![Vec::new(); blocks.len()];
        let mut lines: Vec<Vec<i64>> = vec![Vec::new(); blocks.len()];
        for (n, m) in nodes.items.iter().enumerate() {
            let e = m.find(b"epoch");
            let found = e.filter(|e| present(Some(e)) && e.kind == Kind::Scalar).and_then(|e| index.get(&e.text[..]));
            let Some(&at) = found else {
                let shown: &[u8] = e.filter(|e| present(Some(e)) && e.kind == Kind::Scalar).map_or(&[], |e| &e.text);
                fail!("dbtechtree line ", m.line, ": epoch '", shown, "' is not an id of epochs");
            };
            groups[at].push(n);
            lines[at].push(m.line);
        }
        for (k, ((block, group), lines)) in blocks.iter_mut().zip(&groups).zip(&lines).enumerate() {
            block.nodes = place_list(&nodes, group, lines, block.slots, &msg!("dbtechtree epoch ", k))?;
        }
        drop(index);
        let rc = Arc::new(Layout { epochs: eps, blocks });
        self.layout = Some(rc.clone());
        Ok(rc)
    }

    /// A tech's key: its id, or (epoch + 1) * 1000 + slot.
    fn node_key<W: Part + ?Sized>(&self, p: &Placed, epoch: i64, where_: &W) -> Res<i64> {
        let v = p.map().find(b"mID");
        if !present(v) {
            return Ok((epoch + 1) * 1000 + p.pos);
        }
        let f = table("dbtechtree").find_field("mID").expect("mID is in the record");
        Ok(number(f.name, f.ty, v, where_)? as i32 as i64)
    }

    /// The ids of a table, indexed on first use (the id rules are checked here).
    pub fn get_index(&mut self, t: &'static Table) -> Res<Arc<Index>> {
        if let Some(i) = self.indexes.get(t.name) {
            return Ok(i.clone());
        }
        let mut placed: Vec<Placed> = Vec::new();
        let mut keys: Vec<i64> = Vec::new();
        let mut files: Vec<&str> = Vec::new();
        let doc: Arc<Doc>;
        let all: &[Placed] = if t.container == Container::Techtree || t.container == Container::Epochs {
            let layout = self.get_layout()?;
            for (k, block) in layout.blocks.iter().enumerate() {
                placed.push(Placed { pos: k as i64, list: layout.epochs.clone(), at: k, line: block.line });
                keys.push(k as i64);
                files.push("epochs");
            }
            if t.container == Container::Techtree {
                for (k, block) in layout.blocks.iter().enumerate() {
                    for p in &block.nodes {
                        placed.push(p.clone());
                        keys.push(self.node_key(p, k as i64, &At { what: "dbtechtree", line: p.line })?);
                        files.push("dbtechtree");
                    }
                }
            }
            &placed
        } else {
            doc = self.get_doc(t)?;
            keys.reserve_exact(doc.rows.len());
            for p in &doc.rows {
                keys.push(self.key(t, p, &At { what: t.name, line: p.line })?);
                files.push(t.name);
            }
            &doc.rows
        };
        let mut idx = Index::default();
        idx.keys.reserve(all.len());
        for (n, p) in all.iter().enumerate() {
            let where_ = At { what: files[n], line: p.line };
            let key = keys[n];
            let id = match p.map().find(b"id") {
                Some(v) if present(Some(v)) && v.kind == Kind::Scalar => &v.text,
                _ => {
                    fail!(where_, ": no id");
                }
            };
            if !text::is_id(id) {
                fail!(where_, ": id '", id, "': an id is a lowercase letter, then a-z, 0-9 or _");
            }
            if idx.keys.contains_key(&id[..]) {
                // the first row with this id (the earlier rows all passed)
                let first = (0..n).find(|&m| all[m].map().find(b"id").is_some_and(|v| v.text == *id));
                let also = first.map_or(At { what: "", line: 0 }, |m| At { what: files[m], line: all[m].line });
                fail!(where_, ": duplicate id '", id, "' (also ", also, ")");
            }
            if let Some(other) = idx.ids.get(&key) {
                fail!(where_, ": id '", id, "': key ", key, " is also '", &other[..], "'");
            }
            for rn in t.row_names {
                if rn.row as i64 == key && *id != rn.name.as_bytes() {
                    fail!(where_, ": id '", id, "' does not match row ", key, " ('", rn.name, "')");
                }
            }
            idx.keys.insert(id.clone(), key);
            idx.ids.insert(key, id.clone());
        }
        let rc = Arc::new(idx);
        self.indexes.insert(t.name, rc.clone());
        Ok(rc)
    }

    /// A reference cell -> the integer the record holds.
    fn resolve<W: Part + ?Sized>(&mut self, r: &Ref, ty: Type, v: Option<&Node>, where_: &W, field: &str) -> Res<u32> {
        let Some(v) = v else { return Ok(0) };
        if v.kind != Kind::Scalar {
            fail!(where_, ": ", field, ": a list where a reference belongs");
        }
        let target = table(r.table);
        if r.never && v.text.as_ref() == b"never" {
            return Ok(self.get_index(target)?.keys.len() as u32); // the target's count: no row
        }
        if r.from_one && v.text.as_ref() == b"none" {
            return Ok(0);
        }
        let first = i64::from(r.from_one);
        if text::is_id(&v.text) {
            let idx = self.get_index(target)?;
            let Some(&key) = idx.keys.get(&v.text[..]) else {
                fail!(where_, ": ", field, ": '", &v.text, "' is not an id of ", r.table);
            };
            let key = key + first;
            let (lo, hi) = int_limits(ty);
            if key < lo || key > hi {
                fail!(where_, ": ", field, ": '", &v.text, "' is key ", key, ", out of range");
            }
            return Ok(key as u32);
        }
        let n = parse_int(&v.text, ty).map_err(|e| Failure::new(msg!(where_, ": ", field, ": ", &e.text)))?;
        let none = r.none.iter().any(|&x| x as i64 == n);
        let idx = self.get_index(target)?;
        if !none && (-2147483648..=2147483647).contains(&n) && idx.ids.contains_key(&(n - first)) {
            fail!(where_, ": ", field, ": ", &v.text, " names a row of ", r.table, ": write its id");
        }
        Ok(n as u32)
    }

    fn build_list(&mut self, t: &'static Table, g: &mut Getter) -> Res<Vec<u32>> {
        let name = t.list_name.expect("the table has a list");
        let v = g.get(name);
        let Some(v) = v else { return Ok(Vec::new()) };
        let w = g.where_;
        if v.kind != Kind::List {
            fail!(w, ": ", name, " must be a list");
        }
        let mut out = Vec::with_capacity(v.items.len());
        let r = t.find_ref("@list");
        let ty = if t.list_signed { Type::S32 } else { Type::U32 };
        for x in &v.items {
            if x.kind != Kind::Scalar {
                fail!(w, ": ", name, ": a list where a number belongs");
            }
            if let Some(r) = r {
                out.push(self.resolve(r, ty, Some(x), w, name)?);
            } else {
                out.push(parse_int(&x.text, ty).map_err(|e| Failure::new(msg!(w, ": ", name, ": ", &e.text)))? as u32);
            }
        }
        Ok(out)
    }

    fn attribute_levels(&mut self) -> Res<Arc<HashMap<Vec<u8>, i64>>> {
        if let Some(a) = &self.attributes {
            return Ok(a.clone());
        }
        let mut map: HashMap<Vec<u8>, i64> = HashMap::new();
        if let Some(text) = (self.read)("civbuilder") {
            let d = parse_yaml_shared(&Bytes::from(text))?;
            if let Some(list) = d.find(b"attributes").filter(|l| l.kind == Kind::List) {
                for a in &list.items {
                    let id = a.find(b"id").filter(|i| present(Some(i)) && i.kind == Kind::Scalar);
                    let level = a.find(b"level");
                    if let (Some(id), Some(level)) = (id, level) {
                        if present(Some(level)) {
                            let where_ = At { what: "civbuilder", line: a.line };
                            let n = text::node_int(Some(level), &where_, "level")?;
                            if n < 1 {
                                fail!(where_, ": level must be at least 1");
                            }
                            map.insert(id.text.to_vec(), n);
                        }
                    }
                }
            }
        } else {
            for a in crate::generated::rules_gen::default_attributes() {
                map.insert(a.id.clone(), a.level as i64);
            }
        }
        let rc = Arc::new(map);
        self.attributes = Some(rc.clone());
        Ok(rc)
    }

    /// The attribute-keyed levels -> the record's level pairs; levels past the field's count are the game's alone.
    fn levels(&mut self, t: &'static Table, f: &Field, g: &mut Getter, buf: &mut [u8]) -> Res<()> {
        let key = t.levels_key.expect("the table has a levels key");
        let v = g.get(key);
        let Some(v) = v else { return Ok(()) };
        let w = g.where_;
        if v.kind != Kind::List {
            fail!(w, ": ", key, " must be a list");
        }
        let levels = self.attribute_levels()?;
        for x in &v.items {
            if x.kind != Kind::Map {
                fail!(w, ": ", key, ": a level is a mapping (attribute, value, bonus)");
            }
            for k in x.keys.iter() {
                if !matches!(k.as_ref(), b"attribute" | b"level" | b"value" | b"bonus") {
                    fail!(w, ": ", key, ": unknown key '", k, "'");
                }
            }
            let a = x.find(b"attribute");
            let l = x.find(b"level");
            if present(a) == present(l) {
                fail!(w, ": ", key, ": name the attribute (or a level without one)");
            }
            let lv: i64 = if present(a) {
                let id = scalar_text(a.unwrap(), w, key, "an attribute id")?;
                match levels.get(id) {
                    Some(n) => *n,
                    None => {
                        fail!(w, ": ", key, ": attribute '", id, "' is not an attribute of civbuilder");
                    }
                }
            } else {
                let lv = number("level", Type::S32, l, w)? as i32 as i64;
                if lv < 1 {
                    fail!(w, ": ", key, ": level must be at least 1");
                }
                lv
            };
            if lv > f.count as i64 {
                continue;
            }
            let pair = f.elements_mut(buf).nth(lv as usize - 1).expect("level within the field");
            let vv = x.find(b"value");
            let bv = x.find(b"bonus");
            put_pair(
                pair,
                number("value", Type::F32, if present(vv) { vv } else { None }, w)?,
                number("bonus", Type::F32, if present(bv) { bv } else { None }, w)?,
            );
        }
        Ok(())
    }

    fn build_record(
        &mut self,
        t: &'static Table,
        g: &mut Getter,
        has_key: bool,
        key: i64,
        recs: &mut Vec<u8>,
    ) -> Res<usize> {
        let st = t.record;
        let at = push_record(recs, st.base, st.size as usize);
        let buf = &mut recs[at..at + st.size as usize];
        let w = g.where_;
        let mut text = std::mem::take(&mut self.scratch.text);
        for f in st.fields {
            if t.epoch_flags == Some(f.name) {
                continue; // set from epochs.yaml's lists (epoch_flags)
            }
            if t.levels_field == Some(f.name) {
                self.levels(t, f, g, buf)?; // the attribute-keyed levels
                continue;
            }
            let r = t.find_ref(f.name);
            if f.ty == Type::Str {
                let v = g.get(f.name);
                text_value_into(v, w, f.name, &mut text)?;
                if text.len() >= f.count as usize {
                    fail!(
                        w,
                        ": ",
                        f.name,
                        ": ",
                        text.len(),
                        " bytes, the field holds ",
                        f.count as i64 - 1,
                        " (+ NUL)"
                    );
                }
                let dst = f.bytes_mut(buf);
                dst.fill(0);
                dst[..text.len()].copy_from_slice(&text);
            } else if f.ty == Type::PairF32 {
                let v = g.get(f.name);
                let e = elems(v, f.count as usize, w, f.name)?;
                for (k, pair) in f.elements_mut(buf).enumerate() {
                    let p = elems(e.get(k), 2, w, f.name)?;
                    put_pair(pair, number(f.name, Type::F32, p.get(0), w)?, number(f.name, Type::F32, p.get(1), w)?);
                }
            } else if f.count == 1 {
                let v = g.get(f.name);
                if let Some(n) = v {
                    if n.kind == Kind::List {
                        fail!(w, ": ", f.name, ": a list where a number belongs");
                    }
                }
                let x = if v.is_none() && has_key && t.self_field == Some(f.name) {
                    (key + t.self_offset as i64) as u32
                } else if let Some(r) = r {
                    self.resolve(r, f.ty, v, w, f.name)?
                } else {
                    number(f.name, f.ty, v, w)?
                };
                if let Some(least) = t.least_of(f.name).filter(|&least| (x as i32) < least) {
                    fail!(w, ": ", f.name, " must be at least ", i64::from(least));
                }
                put_scalar(f.bytes_mut(buf), x);
            } else {
                let v = g.get(f.name);
                let e = elems(v, f.count as usize, w, f.name)?;
                for (k, element) in f.elements_mut(buf).enumerate() {
                    let item = e.get(k);
                    if let Some(n) = item {
                        if n.kind == Kind::List {
                            fail!(w, ": ", f.name, ": a list where a number belongs");
                        }
                    }
                    let x = if let Some(r) = r {
                        self.resolve(r, f.ty, item, w, f.name)?
                    } else {
                        number(f.name, f.ty, item, w)?
                    };
                    put_scalar(element, x);
                }
            }
        }
        self.scratch.text = text;
        Ok(at)
    }

    fn build_row(
        &mut self,
        t: &'static Table,
        p: &Placed,
        has_key: bool,
        text_keys: &[&str],
        recs: &mut Vec<u8>,
    ) -> Res<Row> {
        let m = p.map();
        let mut where_ = std::mem::take(&mut self.scratch.place);
        where_.clear();
        At { what: if t.container == Container::Epochs { "epochs" } else { t.name }, line: p.line }.put(&mut where_);
        if let Some(id) = m.find(b"id") {
            if present(Some(id)) && id.kind == Kind::Scalar {
                where_.extend_from_slice(b" (id ");
                where_.extend_from_slice(&id.text);
                where_.push(b')');
            }
        }
        let mut g = Getter::reusing(m, &where_, std::mem::take(&mut self.scratch.used));
        g.get("row");
        g.get("id");
        for k in text_keys {
            g.get(k);
        }
        let mut r = Row { filled: true, ..Row::default() };
        r.rec = self.build_record(t, &mut g, has_key, p.pos, recs)?;
        if !t.lead.is_empty() {
            r.lead = build_lead(t, &mut g)?;
        }
        if t.list_name.is_some() {
            r.list = self.build_list(t, &mut g)?;
        }
        g.leftover()?;
        self.scratch.used = g.into_used();
        self.scratch.place = where_;
        Ok(r)
    }

    /// A per-epoch flag array (dbmusic mInEpoch) from epochs.yaml's lists.
    fn epoch_flags(&mut self, t: &'static Table, rows: &[Row], listed: &[bool], recs: &mut [u8]) -> Res<()> {
        let f = t.find_field(t.epoch_flags.expect("flags")).expect("the field is in the record");
        let key = t.epoch_key.expect("the epoch key");
        let layout = self.get_layout()?;
        let self_ref = Ref { field: key, table: t.name, none: &[], never: false, from_one: false };
        for (k, block) in layout.blocks.iter().take(f.count as usize).enumerate() {
            let v = layout.epoch(k).find(key.as_bytes());
            let where_ = At { what: "epochs", line: block.line };
            let Some(v) = v.filter(|v| present(Some(v))) else { continue };
            if v.kind != Kind::List {
                fail!(where_, ": ", key, " must be a list");
            }
            for x in &v.items {
                let pos = self.resolve(&self_ref, Type::S32, Some(x), &where_, key)? as i32 as i64;
                if pos < 0 || pos as usize >= rows.len() || !listed[pos as usize] {
                    fail!(where_, ": ", key, ": '", &x.text, "' names no row of ", t.name);
                }
                f.bytes_mut(&mut recs[rows[pos as usize].rec..])[k] = 1;
            }
        }
        Ok(())
    }

    fn write_record(rec_or_hole: &Row, hole: &[u8], recs: &[u8], out: &mut Vec<u8>) {
        let size = hole.len();
        out.extend_from_slice(if rec_or_hole.filled { &recs[rec_or_hole.rec..rec_or_hole.rec + size] } else { hole });
    }

    fn write_list(r: &Row, out: &mut Vec<u8>) {
        put32(out, r.list.len() as u32);
        for v in &r.list {
            put32(out, *v);
        }
    }

    fn write_lead(r: &Row, count: usize, out: &mut Vec<u8>) {
        if r.filled {
            for text in &r.lead[..count] {
                put32(out, text.len() as u32);
                out.extend_from_slice(text);
            }
        } else {
            out.resize(out.len() + 4 * count, 0); // empty texts
        }
    }

    /// Row storage for n rows, or a failure as the C++ vector's allocation failure (`Run` reports it the same way).
    /// Past `MAX_ROWS` it fails without asking: macOS and Linux overcommit, so a reservation of billions of rows
    /// succeeds there and the process is killed when the rows are written, where Windows refuses it. The limit makes
    /// every platform refuse the same tables. `unlisted` is how many more rows of the table the text may leave out
    /// ([`MAX_UNLISTED`]); this list's come off it.
    fn row_slots(name: &str, n: i64, listed: usize, unlisted: &mut i64) -> Res<Vec<Row>> {
        /// 16,777,216 rows, thousands of times any real table: a count past it is a typo or a broken file.
        const MAX_ROWS: i64 = 1 << 24;
        let mut rows: Vec<Row> = Vec::new();
        *unlisted -= n - listed as i64;
        if *unlisted < 0 || !(0..=MAX_ROWS).contains(&n) || rows.try_reserve_exact(n as usize).is_err() {
            fail!(name, ": bad allocation");
        }
        rows.resize_with(n as usize, Row::default);
        Ok(rows)
    }

    /// Compiles a table's text into its db file bytes; the first problem is returned with its place.
    pub fn compile(&mut self, t: &'static Table) -> Res<Vec<u8>> {
        if t.text_only {
            fail!(t.name, ": a text-only table (it compiles into dbtechtree)");
        }
        self.get_index(t)?; // the ids are checked even where nothing references the table
        let hole = new_record(t.hole, t.record.size as usize);
        let leads = lead_count(t);
        let mut out: Vec<u8> = Vec::new();
        if t.container == Container::Techtree {
            let te = table("epochs");
            self.get_index(te)?;
            const EPOCH_KEYS: [&str; 3] = ["slots", "music", "citizen"];
            const NODE_KEYS: [&str; 1] = ["epoch"];
            let the_id = t.find_field("mID").expect("mID");
            let layout = self.get_layout()?;
            let mut recs: Vec<u8> = Vec::new();
            let mut unlisted = MAX_UNLISTED;
            for (k, b) in layout.blocks.iter().enumerate() {
                let k64 = k as i64;
                let at = Placed { pos: k64, list: layout.epochs.clone(), at: k, line: b.line };
                recs.clear();
                reserve(&mut recs, t.record.size as usize * (b.nodes.len() + 1), t.name)?;
                let ep = self.build_row(te, &at, false, &EPOCH_KEYS, &mut recs)?;
                for dv in te.derived {
                    if !present(layout.epoch(k).find(dv.field.as_bytes())) {
                        let f = te.find_field(dv.field).expect("derived field");
                        put_scalar(f.bytes_mut(&mut recs[ep.rec..]), (dv.a as i64 * k64 + dv.b as i64) as u32);
                    }
                }
                let mut n = b.slots;
                for p in &b.nodes {
                    n = n.max(p.pos + 1);
                }
                let mut rows = Content::row_slots(t.name, n, b.nodes.len(), &mut unlisted)?;
                for p in &b.nodes {
                    let r = self.build_row(t, p, false, &NODE_KEYS, &mut recs)?;
                    if !present(p.map().find(b"mID")) {
                        put_scalar(the_id.bytes_mut(&mut recs[r.rec..]), ((k64 + 1) * 1000 + p.pos) as u32);
                    }
                    rows[p.pos as usize] = r;
                }
                reserve(&mut out, 8 + (rows.len() + 1) * (t.record.size as usize + 8), t.name)?;
                put32(&mut out, rows.len() as u32);
                Content::write_record(&ep, &hole, &recs, &mut out);
                Content::write_list(&ep, &mut out);
                for r in &rows {
                    Content::write_record(r, &hole, &recs, &mut out);
                    Content::write_list(r, &mut out);
                }
            }
            self.docs.remove("epochs");
            self.layout = None;
        } else {
            let d = self.get_doc(t)?;
            let mut n = d.total;
            for p in &d.rows {
                n = n.max(p.pos + 1);
            }
            let mut rows = Content::row_slots(t.name, n, d.rows.len(), &mut { MAX_UNLISTED })?;
            let mut listed = vec![false; n as usize];
            let mut recs: Vec<u8> = Vec::new();
            reserve(&mut recs, t.record.size as usize * d.rows.len(), t.name)?;
            for p in &d.rows {
                rows[p.pos as usize] = self.build_row(t, p, true, &[], &mut recs)?;
                listed[p.pos as usize] = true;
            }
            if t.epoch_flags.is_some() {
                self.epoch_flags(t, &rows, &listed, &mut recs)?;
            }
            reserve(&mut out, 4 + rows.len() * t.record.size as usize, t.name)?;
            if t.container == Container::Count || t.container == Container::Lead {
                put32(&mut out, rows.len() as u32);
            }
            for r in &rows {
                if t.container == Container::Lead {
                    Content::write_lead(r, leads, &mut out);
                }
                Content::write_record(r, &hole, &recs, &mut out);
                if t.container == Container::Events {
                    Content::write_list(r, &mut out);
                }
            }
        }
        // the parsed text is no longer needed once the table is built (its ids stay indexed)
        self.docs.remove(t.name);
        Ok(out)
    }

    /// A document of the data path parsed: a rules document, or a db table's text read for its text-only keys.
    /// None when the reader has no such text; the content's overrides are applied.
    pub fn document(&mut self, name: &str) -> Res<Option<Node>> {
        let Some(text) = (self.read)(name) else { return Ok(None) };
        let mut doc = Self::parse_document(name, Bytes::from(text))?;
        self.overrides.apply(name, &mut doc);
        Ok(Some(doc))
    }

    /// Parse and validate a supplied document without consulting the
    /// loading host's command-line overrides.
    pub(crate) fn parse_document(name: &str, bytes: Bytes) -> Res<Node> {
        let doc = parse_yaml_shared(&bytes).map_err(|e| Failure::new(msg!(name, " ", &e.text)))?;
        if doc.kind != Kind::Map {
            fail!(name, ": the document is not a mapping");
        }
        if let Some(n) = doc.find(b"eedata").filter(|n| !n.is_missing()) {
            if n.kind != Kind::Scalar || n.text != name.as_bytes() {
                let shown: &[u8] = if n.kind == Kind::Scalar { &n.text } else { &[] };
                fail!(name, ": the file says it is '", shown, "'");
            }
        }
        if let Some(f) = doc.find(b"format").filter(|n| !n.is_missing()) {
            if f.kind != Kind::Scalar || f.text != FORMAT_VERSION.to_string().as_bytes() {
                let shown: &[u8] = if f.kind == Kind::Scalar { &f.text } else { &[] };
                fail!(name, ": format ", shown, ", the game reads format ", FORMAT_VERSION);
            }
        }
        Ok(doc)
    }

    /// The key of the row of a table that the node names (its row position; dbtechtree and epochs: the tech id).
    pub fn key_of<W: Part + ?Sized>(
        &mut self,
        table_name: &str,
        id: Option<&Node>,
        where_: &W,
        field: &str,
    ) -> Res<i64> {
        let Some(t) = find_table(table_name.as_bytes()) else {
            fail!(where_, ": ", field, ": ", table_name, " is not a db table");
        };
        let text = text::node_scalar(id, where_, field)?;
        if !text::is_id(text) {
            fail!(where_, ": ", field, ": '", text, "' is not an id (a lowercase letter, then a-z, 0-9 or _)");
        }
        let idx = self.get_index(t)?;
        match idx.keys.get(text) {
            Some(k) => Ok(*k),
            None => {
                fail!(where_, ": ", field, ": '", text, "' is not an id of ", table_name);
            }
        }
    }

    /// Takes other ids for a table than those of its text: references are looked up among them from here on.
    pub fn set_ids(&mut self, table: &'static Table, ids: BTreeMap<i64, Bytes>) {
        let keys = ids.iter().map(|(key, id)| (id.clone(), *key)).collect();
        self.indexes.insert(table.name, Arc::new(Index { keys, ids }));
    }

    /// The number of listed rows of a table (epochs: the epoch count).
    pub fn count(&mut self, table_name: &str) -> Res<i64> {
        let Some(t) = find_table(table_name.as_bytes()) else {
            fail!(table_name, " is not a db table");
        };
        Ok(self.get_index(t)?.keys.len() as i64)
    }

    /// The ids of a table's listed rows by key (`Index::ids`).
    pub fn ids(&mut self, table_name: &str) -> Res<Arc<Index>> {
        let Some(t) = find_table(table_name.as_bytes()) else {
            fail!(table_name, ": not a db table with a text form");
        };
        self.get_index(t)
    }
}

fn int_limits(t: Type) -> (i64, i64) {
    match t {
        Type::S8 => (-128, 127),
        Type::U8 | Type::Bool => (0, 255),
        Type::S16 => (-32768, 32767),
        Type::U16 => (0, 65535),
        Type::S32 => (-2147483648, 2147483647),
        _ => (0, 4294967295),
    }
}

/// One table on its own (no other table's text: a reference by id to another table is an error).
pub fn compile_table(table_name: &[u8], text: &[u8]) -> Res<Vec<u8>> {
    let Some(t) = find_table(table_name) else {
        fail!(table_name, ": not a db table with a text form");
    };
    let owned = text.to_vec();
    let name = t.name;
    let mut c = Content::new(Box::new(move |n: &str| if n == name { Some(owned.clone()) } else { None }));
    c.compile(t)
}

/// The text file extension of a db table (or a rules document).
pub fn text_extension(name: &[u8]) -> Option<&'static str> {
    if let Some(t) = find_table(name) {
        return Some(if t.yaml { ".yaml" } else { ".csv" });
    }
    if crate::generated::rules_gen::DOCUMENTS.iter().any(|d| d.as_bytes() == name) {
        return Some(".yaml");
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap as Map;

    fn content_of(files: &[(&str, &str)]) -> Content {
        let map: Map<String, Vec<u8>> = files.iter().map(|(n, t)| (n.to_string(), t.as_bytes().to_vec())).collect();
        Content::new(Box::new(move |n: &str| map.get(n).cloned()))
    }

    fn err_text(r: Res<Vec<u8>>) -> String {
        String::from_utf8_lossy(&r.unwrap_err().text).into_owned()
    }

    // dbworld: 24-byte records { i32 mLongValue? ... } are synthetic here: rows are built from the spec's fields, so
    // these tests pin the compiler's shape, not retail values.
    fn dbworld_csv(rows: &str) -> String {
        format!("#eedata dbworld\n#format 3\nrow,id,mFloatValue,mFloatValue2,mLongValue,mLongValue2\n{rows}")
    }

    #[test]
    fn numeric_elements_stay_between_their_neighbors() {
        for ty in [Type::U8, Type::S16, Type::F32, Type::PairF32] {
            let f = Field { name: "values", offset: 1, count: 3, ty };
            let width = ty.size();
            let mut record = [0xab; 26];
            let dst = f.elements_mut(&mut record).nth(1).unwrap();
            let bits = 0xffc0_1234;
            if ty == Type::PairF32 {
                put_pair(dst, bits, 0x8000_0000);
            } else {
                put_scalar(dst, bits);
            }
            let start = 1 + width;
            let end = start + width;
            assert!(record[..start].iter().chain(&record[end..]).all(|&b| b == 0xab));
            assert_eq!(&record[start..end], &[0x34, 0x12, 0xc0, 0xff, 0, 0, 0, 0x80][..width]);
        }
    }

    #[test]
    fn compile_single_csv_table_gives_the_records() {
        let text = dbworld_csv("0,gatherers_per_resource_max,1.5,0,7,2\n");
        let t = table("dbworld");
        let mut c = content_of(&[("dbworld", &text)]);
        // row 0's id must match the spec's row name when the spec names it
        let out = c.compile(t);
        // rows without a spec name are allowed; row 0 has no required name in dbworld's row_names unless listed
        let bytes = match out {
            Ok(b) => b,
            Err(e) => panic!("{}", String::from_utf8_lossy(&e.text)),
        };
        assert_eq!(bytes.len(), 4 + t.record.size as usize);
        let rec = &bytes[4..4 + t.record.size as usize];
        let f = t.find_field("mFloatValue").unwrap();
        let v = u32::from_le_bytes(rec[f.offset as usize..f.offset as usize + 4].try_into().unwrap());
        assert_eq!(v, 1.5f32.to_bits());
        let f = t.find_field("mLongValue").unwrap();
        let v = i32::from_le_bytes(rec[f.offset as usize..f.offset as usize + 4].try_into().unwrap());
        assert_eq!(v, 7);
    }

    #[test]
    fn duplicate_ids_are_rejected() {
        let text = dbworld_csv("0,a_b,1,0,0,0\n1,a_b,1,0,0,0\n");
        let mut c = content_of(&[("dbworld", &text)]);
        assert!(err_text(c.compile(table("dbworld"))).contains("duplicate id 'a_b'"));
    }

    #[test]
    fn missing_id_is_rejected() {
        let text = dbworld_csv("0,,1,0,0,0\n");
        let mut c = content_of(&[("dbworld", &text)]);
        assert!(err_text(c.compile(table("dbworld"))).contains("no id"));
    }

    #[test]
    fn bad_rows_are_rejected_with_their_place() {
        let text = dbworld_csv("5,x,1,0,0,0\n3,y,1,0,0,0\n");
        let mut c = content_of(&[("dbworld", &text)]);
        assert!(err_text(c.compile(table("dbworld"))).contains("row 3 is not after the previous row (5)"));
    }

    #[test]
    fn wrong_table_name_and_format_are_errors() {
        let mut c = content_of(&[("dbworld", "#eedata dbsounds\n#format 3\nrow,id,mFloatValue\n")]);
        assert!(err_text(c.compile(table("dbworld"))).contains("the file says it is 'dbsounds'"));
        let mut c = content_of(&[("dbworld", "#format 2\nrow,id\n")]);
        assert!(err_text(c.compile(table("dbworld"))).contains("this loader reads format 3"));
    }

    #[test]
    fn unknown_column_and_directive_are_errors() {
        let mut c = content_of(&[("dbworld", "#colour blue\nrow,id\n")]);
        assert!(err_text(c.compile(table("dbworld"))).contains("unknown directive colour"));
        let mut c = content_of(&[("dbworld", "row,id,nosuch\n0,x,1\n")]);
        assert!(err_text(c.compile(table("dbworld"))).contains("unknown column nosuch"));
    }

    #[test]
    fn missing_table_text_is_reported_when_referenced() {
        let mut c = content_of(&[]);
        let err = err_text(c.compile(table("dbworld")));
        assert!(err.contains("referenced, but the table has no text form here"), "{err}");
    }

    #[test]
    fn text_only_table_cannot_be_compiled_on_its_own() {
        let mut c = content_of(&[]);
        assert!(err_text(c.compile(table("epochs"))).contains("a text-only table"));
    }

    #[test]
    fn huge_row_counts_fail_as_allocation_failures() {
        // refused on every platform, not only where the allocation fails (one past the limit too)
        for rows in ["4294967295", "16777217", "65537"] {
            let text = format!("#rows {rows}\nrow,id\n");
            let mut c = content_of(&[("dbworld", &text)]);
            assert!(err_text(c.compile(table("dbworld"))).contains("bad allocation"), "{rows}");
        }
    }

    #[test]
    fn only_the_rows_left_out_are_limited() {
        let compile = |text: &str| content_of(&[("dbworld", text)]).compile(table("dbworld"));
        let size = table("dbworld").record.size as usize;
        for (last, fits) in [(65_536, true), (65_537, false)] {
            // 65,536 or 65,537 unlisted rows, then the one that is
            let built = compile(&dbworld_csv(&format!("{last},far,1,0,0,0\n")));
            assert_eq!(built.as_ref().map(Vec::len).ok(), fits.then_some(4 + (last + 1) * size), "{last}");
        }
        // more rows than that, listed
        let rows: String = (1_000..71_000).map(|i| format!("{i},r{i},1,0,0,0\n")).collect();
        let built = compile(&dbworld_csv(&rows)).map_err(|e| String::from_utf8_lossy(&e.text).into_owned());
        assert_eq!(built.map(|b| b.len()), Ok(4 + 71_000 * size));
    }

    #[test]
    fn hole_rows_and_gaps_are_written() {
        let text = dbworld_csv("2,two,1,0,0,0\n");
        let t = table("dbworld");
        let mut c = content_of(&[("dbworld", &text)]);
        let bytes = c.compile(t).unwrap();
        let size = t.record.size as usize;
        assert_eq!(bytes.len(), 4 + 3 * size); // dbworld: a count, then the rows
                                               // an unlisted row carries the table's hole record (zeros here unless the spec says otherwise)
        let hole = new_record(t.hole, size);
        assert_eq!(&bytes[4..4 + size], hole.as_slice());
    }

    #[test]
    fn ids_and_counts_and_keys() {
        let text = dbworld_csv("0,alpha,1,0,0,0\n1,beta,1,0,0,0\n");
        let mut c = content_of(&[("dbworld", &text)]);
        assert_eq!(c.count("dbworld").unwrap(), 2);
        let ids = c.ids("dbworld").unwrap();
        assert_eq!(&*ids.ids[&1], b"beta");
        let doc = c.get_doc(table("dbworld")).unwrap();
        let parsed = &doc.rows[1].map().find(b"id").unwrap().text;
        assert_eq!(ids.ids[&1].as_ptr(), parsed.as_ptr());
        assert_eq!(ids.keys.get_key_value(&b"beta"[..]).unwrap().0.as_ptr(), parsed.as_ptr());
        let id = Node::scalar(b"alpha".to_vec(), false, 1);
        assert_eq!(c.key_of("dbworld", Some(&id), b"w", "f").unwrap(), 0);
        let bad = Node::scalar(b"zeta".to_vec(), false, 1);
        assert!(String::from_utf8_lossy(&c.key_of("dbworld", Some(&bad), b"w", "f").unwrap_err().text)
            .contains("is not an id of dbworld"));
        let not_id = Node::scalar(b"Bad".to_vec(), false, 1);
        assert!(String::from_utf8_lossy(&c.key_of("dbworld", Some(&not_id), b"w", "f").unwrap_err().text)
            .contains("is not an id (a lowercase letter"));
        assert!(c.ids("nosuch").is_err());
        assert!(c.count("nosuch").is_err());
    }

    #[test]
    fn extension_of_tables_and_documents() {
        assert_eq!(text_extension(b"dbWorld"), Some(".csv"));
        assert_eq!(text_extension(b"combat"), Some(".yaml"));
        assert_eq!(text_extension(b"nope"), None);
    }

    #[test]
    fn compile_table_alone() {
        let text = dbworld_csv("0,solo,2,0,0,0\n");
        assert!(compile_table(b"dbworld", text.as_bytes()).is_ok());
        assert!(compile_table(b"nosuch", b"").unwrap_err().text.starts_with(b"nosuch: not a db table"));
    }

    #[test]
    fn a_list_column_far_past_the_others_is_refused() {
        let t = table("dbtechtree");
        let list = t.list_name.unwrap();
        let head = format!("#eedata {}\n#format 3\nid,{list}[4294967295]\n", t.name);
        let parse = |cell: &str| parse_doc(t, format!("{head}a,{cell}\n").into_bytes());
        let e = parse("1").err().unwrap();
        assert!(String::from_utf8_lossy(&e.text).contains("the list has a gap"), "{e:?}");
        assert!(parse("").is_ok()); // an empty column is no element
    }

    #[test]
    fn an_attribute_level_below_one_is_refused() {
        let table_text =
            "eedata: dbcivilization\nformat: 3\nrecords:\n  - id: x\n    levels:\n      - {attribute: a, value: 1}\n";
        for level in ["0", "-1"] {
            let civ = format!("attributes:\n  - id: a\n    level: {level}\n");
            let mut c = content_of(&[("dbcivilization", table_text), ("civbuilder", &civ)]);
            let e = err_text(c.compile(table("dbcivilization")));
            assert!(e.contains("civbuilder line 2: level must be at least 1"), "{level}: {e}");
        }
    }

    #[test]
    fn lead_specs() {
        assert_eq!(lead_spec("Name"), ("Name", "", 0));
        assert_eq!(lead_spec("Name[4]"), ("Name", "", 4));
        assert_eq!(lead_spec("A|B[8]"), ("A", "B", 8));
    }

    #[test]
    fn csv_rows_share_keys_only_for_matching_columns() {
        let csv = parse_csv(b"a,b,c\n1,,2\n3,,4\n,5,6\n,,\n7,,8\n").unwrap();
        let list = csv_records(&csv.header, &[vec![], vec![], vec![]], csv.rows, &csv.row_lines);
        let rows = &list.items;
        assert!(std::sync::Arc::ptr_eq(&rows[0].keys, &rows[1].keys));
        assert_eq!(rows[1].find(b"c").unwrap().text.as_ref(), b"4");
        assert!(rows[2].find(b"a").is_none());
        assert_eq!(rows[2].find(b"b").unwrap().text.as_ref(), b"5");
        assert!(rows[3].keys.is_empty());
        assert_eq!(rows[4].find(b"a").unwrap().text.as_ref(), b"7");
    }

    #[test]
    fn column_names() {
        assert_eq!(split_column(b"mDamage[3]").unwrap(), (b"mDamage".as_slice(), vec![3]));
        assert_eq!(split_column(b"mPair[1][0]").unwrap(), (b"mPair".as_slice(), vec![1, 0]));
        assert_eq!(split_column(b"plain").unwrap(), (b"plain".as_slice(), vec![]));
        assert!(split_column(b"x[]").is_none());
        assert!(split_column(b"x[a]").is_none());
        assert!(split_column(b"[1]").is_none());
    }

    #[test]
    fn a_class_stands_on_at_least_one_tile() {
        let compile = |size: &str| {
            let objects = format!("row,id,mTileSize\n0,hut,1\n1,farm,{size}\n");
            content_of(&[("dbobjects", &objects)]).compile(table("dbobjects"))
        };
        for size in ["0", "-1", ""] {
            let e = err_text(compile(size));
            assert!(e.contains("dbobjects line 3 (id farm): mTileSize must be at least 1"), "{size}: {e}");
        }
        assert!(compile("1").is_ok());
    }

    #[test]
    fn techtree_from_csv() {
        // epochs.yaml's one epoch with two slots; dbtechtree.csv's techs: an epoch column, the list as parents[k]
        let epochs = "records:\n  - id: stone_age\n    slots: 2\n";
        let techs = "#eedata dbtechtree\n#format 3\nepoch,row,id,parents[0],parents[1],parents[2]\n\
                     stone_age,1,t_one,5,6,\nstone_age,,t_two,,,\n";
        let objects = "row,id\n";
        let mut c = content_of(&[("epochs", epochs), ("dbtechtree", techs), ("dbobjects", objects)]);
        let out = c.compile(table("dbtechtree")).unwrap_or_else(|e| panic!("{}", String::from_utf8_lossy(&e.text)));
        let size = table("dbtechtree").record.size as usize;
        let u32_at = |at: usize| u32::from_le_bytes(out[at..at + 4].try_into().unwrap());
        // the block: 3 slots (t_two takes the next free one, 2), the epoch record and its empty list, then the slots
        assert_eq!(u32_at(0), 3);
        let slot = |k: usize| 4 + (size + 4) + k * (size + 4);
        assert_eq!(u32_at(slot(0) + size), 0);
        assert_eq!((u32_at(slot(1) + size), u32_at(slot(1) + size + 4), u32_at(slot(1) + size + 8)), (2, 5, 6));
        assert_eq!(u32_at(slot(2) + 8 + size), 0); // after slot 1's two parents
        assert_eq!(out.len(), slot(3) + 8);
        let id = table("dbtechtree").find_field("mID").unwrap().offset as usize;
        assert_eq!(u32_at(slot(1) + id), 1001);
        assert_eq!(u32_at(slot(2) + 8 + id), 1002);
        // a #rows directive and a column that is not the list's are refused
        let rows = techs.replace("#format 3\n", "#format 3\n#rows 4\n");
        let mut c = content_of(&[("epochs", epochs), ("dbtechtree", &rows), ("dbobjects", objects)]);
        assert!(err_text(c.compile(table("dbtechtree"))).contains("unknown directive rows"));
        let pair = techs.replace("parents[2]", "parents[2][0]");
        let mut c = content_of(&[("epochs", epochs), ("dbtechtree", &pair), ("dbobjects", objects)]);
        assert!(err_text(c.compile(table("dbtechtree"))).contains("unknown column parents[2][0]"));
    }
}
