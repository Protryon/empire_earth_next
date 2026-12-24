//! A db table held as rows that a script changes by row and field name. The rows are the table's compiled records
//! (`Content::compile`), so a number a script reads or writes is the number the game holds: a reference is the row's
//! place, as in OpenEE64. `emit` turns the rows back into the table's text.

use ee_data::content::lead_spec;
use ee_data::node::{Bytes, Node};
use ee_data::spec::{Container, Field, Table, Type};
use std::sync::Arc;

/// A field's value on its way in or out.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Number(f64),
    Text(Vec<u8>),
}

/// Where a field's values are in a row.
#[derive(Clone, Copy, Debug)]
pub enum Slot {
    /// The strings before the record: `count` of them, `stride` apart.
    Lead {
        first: usize,
        stride: usize,
        count: usize,
    },
    Record(&'static Field),
    /// The list after the record, which grows and shrinks.
    List,
}

#[derive(Clone, Debug)]
pub struct Name {
    /// The field's name in the record layout (`mIronCost`).
    pub layout: &'static str,
    /// The name a script gives it (`iron_cost`).
    pub script: String,
    pub slot: Slot,
}

/// A field of a table, by its place among the table's names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FieldId(pub usize);

/// Names a row for as long as it exists, wherever it moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Serial(pub u64);

#[derive(Clone, Debug)]
pub struct Row {
    pub serial: Serial,
    pub record: Vec<u8>,
    pub lead: Vec<Vec<u8>>,
    pub list: Vec<u32>,
    /// The tech tree: an epoch's own row; its technologies follow it.
    pub is_epoch: bool,
    /// The row's id in the table's text; None for a new row and for a place no row is listed at.
    pub id: Option<Bytes>,
    /// The row's YAML mapping, for what its text says and the record does not hold.
    pub text: Option<Arc<Node>>,
    /// A script said whether the technology belongs to no epoch.
    pub no_epoch: Option<bool>,
    /// A mod's screen is made from it (`ee.ui`): it is in no table of the game's.
    pub is_screen: bool,
}

#[derive(Clone, Debug)]
pub struct ModTable {
    pub spec: &'static Table,
    pub rows: Vec<Row>,
    pub changed: bool,
    names: Arc<[Name]>,
    next_serial: u64,
}

/// A field's name for a script, made from the layout's by one rule: leading underscores and the member prefix `m` go,
/// a word starts at a capital after a lower-case letter or a digit and at the last capital of a run that a lower-case
/// letter follows, and the words are lower case, joined by underscores (`mIronCost` -> `iron_cost`, `mNameID` ->
/// `name_id`, `mCost2` -> `cost2`).
pub fn script_name(layout: &str) -> String {
    let plain = layout.trim_start_matches('_').as_bytes();
    let member = plain.len() >= 2 && plain[0] == b'm' && (plain[1].is_ascii_uppercase() || plain[1].is_ascii_digit());
    let text = if member { &plain[1..] } else { plain };
    let mut name = String::with_capacity(text.len() + 4);
    for (i, c) in text.iter().enumerate() {
        if i > 0 && c.is_ascii_uppercase() {
            let before = text[i - 1];
            let ends_run = before.is_ascii_uppercase() && text.get(i + 1).is_some_and(u8::is_ascii_lowercase);
            if before.is_ascii_lowercase() || before.is_ascii_digit() || ends_run {
                name.push('_');
            }
        }
        name.push(c.to_ascii_lowercase() as char);
    }
    name
}

/// Whether a field holds a string's id, which a script writes and reads as the string's key.
pub fn holds_string_id(layout: &str) -> bool {
    const END: &str = "nameid";
    layout.contains("String") || (layout.len() > END.len() && layout.to_ascii_lowercase().ends_with(END))
}

fn names_of(spec: &'static Table) -> Arc<[Name]> {
    let mut names = Vec::new();
    let mut add = |layout: &'static str, slot| names.push(Name { layout, script: script_name(layout), slot });
    let mut first = 0;
    for lead in spec.lead {
        let (a, b, n) = lead_spec(lead);
        let count = n.max(1);
        let stride = if b.is_empty() { 1 } else { 2 };
        add(a, Slot::Lead { first, stride, count });
        if !b.is_empty() {
            add(b, Slot::Lead { first: first + 1, stride, count });
        }
        first += stride * count;
    }
    for f in spec.record.fields {
        add(f.name, Slot::Record(f));
    }
    if let Some(list) = spec.list_name {
        add(list, Slot::List);
    }
    names.into()
}

/// The values of a type that is not a float: the least and the greatest.
fn whole_limits(ty: Type) -> Option<(f64, f64)> {
    Some(match ty {
        Type::S8 => (-128.0, 127.0),
        Type::U8 => (0.0, 255.0),
        Type::Bool => (0.0, 1.0),
        Type::S16 => (-32768.0, 32767.0),
        Type::U16 => (0.0, 65535.0),
        Type::S32 => (-2147483648.0, 2147483647.0),
        Type::U32 => (0.0, 4294967295.0),
        Type::F32 | Type::PairF32 | Type::Str => return None,
    })
}

pub fn text_of(bytes: &[u8]) -> &[u8] {
    &bytes[..bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len())]
}

/// Element `k` of a number field of a record.
pub fn read_number(record: &[u8], f: &Field, k: usize) -> f64 {
    let size = if f.ty == Type::PairF32 { 4 } else { f.ty.size() };
    let at = &record[f.offset as usize + size * k..];
    let word = || [at[0], at[1], at[2], at[3]];
    match f.ty {
        Type::S8 => at[0] as i8 as f64,
        Type::U8 | Type::Bool | Type::Str => at[0] as f64,
        Type::S16 => i16::from_le_bytes([at[0], at[1]]) as f64,
        Type::U16 => u16::from_le_bytes([at[0], at[1]]) as f64,
        Type::S32 => i32::from_le_bytes(word()) as f64,
        Type::U32 => u32::from_le_bytes(word()) as f64,
        Type::F32 | Type::PairF32 => f32::from_le_bytes(word()) as f64,
    }
}

/// Writes a number the field's type can hold.
pub fn write_number(record: &mut [u8], f: &Field, k: usize, v: f64) {
    let size = if f.ty == Type::PairF32 { 4 } else { f.ty.size() };
    let bits = match f.ty {
        Type::F32 | Type::PairF32 => (v as f32).to_bits(),
        _ => v as i64 as u32,
    };
    let at = f.offset as usize + size * k;
    record[at..at + size].copy_from_slice(&bits.to_le_bytes()[..size]);
}

/// Reads a table's compiled bytes from the front.
struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (head, rest) = self.0.split_at_checked(n)?;
        self.0 = rest;
        Some(head)
    }
    fn word(&mut self) -> Option<u32> {
        self.take(4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
    fn list(&mut self) -> Option<Vec<u32>> {
        let n = self.word()? as usize;
        self.take(n.checked_mul(4)?).map(|b| b.as_chunks::<4>().0.iter().map(|w| u32::from_le_bytes(*w)).collect())
    }
    fn row(&mut self, spec: &Table, leads: usize, is_epoch: bool) -> Option<Row> {
        let mut lead = Vec::with_capacity(leads);
        for _ in 0..leads {
            let n = self.word()? as usize;
            lead.push(self.take(n)?.to_vec());
        }
        let record = self.take(spec.record.size as usize)?.to_vec();
        let list = if has_list(spec) { self.list()? } else { Vec::new() };
        Some(Row {
            serial: Serial(0),
            record,
            lead,
            list,
            is_epoch,
            id: None,
            text: None,
            no_epoch: None,
            is_screen: false,
        })
    }
}

fn has_list(spec: &Table) -> bool {
    matches!(spec.container, Container::Events | Container::Techtree)
}

impl ModTable {
    /// The rows of a table's compiled bytes; None when they are not this table's form.
    pub fn load(spec: &'static Table, data: &[u8]) -> Option<ModTable> {
        let names = names_of(spec);
        let leads = names.iter().map(|n| if let Slot::Lead { count, .. } = n.slot { count } else { 0 }).sum();
        let mut from = Reader(data);
        let mut rows = Vec::new();
        match spec.container {
            Container::Techtree => {
                while !from.0.is_empty() {
                    let techs = from.word()?;
                    rows.push(from.row(spec, 0, true)?);
                    for _ in 0..techs {
                        rows.push(from.row(spec, 0, false)?);
                    }
                }
            }
            Container::Count | Container::Lead => {
                for _ in 0..from.word()? {
                    rows.push(from.row(spec, leads, false)?);
                }
            }
            Container::Fixed | Container::Events => {
                while !from.0.is_empty() {
                    rows.push(from.row(spec, 0, false)?);
                }
            }
            Container::Epochs => return None,
        }
        if !from.0.is_empty() {
            return None;
        }
        for (i, row) in rows.iter_mut().enumerate() {
            row.serial = Serial(i as u64);
        }
        Some(ModTable { spec, next_serial: rows.len() as u64, rows, changed: false, names })
    }

    /// The table's compiled bytes as it stands: `load`'s way back.
    pub fn save(&self) -> Vec<u8> {
        let mut out = Vec::new();
        let word = |out: &mut Vec<u8>, n: usize| out.extend_from_slice(&(n as u32).to_le_bytes());
        if matches!(self.spec.container, Container::Count | Container::Lead) {
            word(&mut out, self.rows.len());
        }
        for (i, row) in self.rows.iter().enumerate() {
            if row.is_epoch {
                word(&mut out, self.group_end(i) - i - 1);
            }
            for text in &row.lead {
                word(&mut out, text.len());
                out.extend_from_slice(text);
            }
            out.extend_from_slice(&row.record);
            if has_list(self.spec) {
                word(&mut out, row.list.len());
                row.list.iter().for_each(|v| out.extend_from_slice(&v.to_le_bytes()));
            }
        }
        out
    }

    pub fn is(&self, name: &str) -> bool {
        self.spec.name == name
    }

    pub fn is_tech_tree(&self) -> bool {
        self.spec.container == Container::Techtree
    }

    pub fn find_serial(&self, serial: Serial) -> Option<usize> {
        // (a row is mostly where it was made)
        let at = serial.0 as usize;
        if self.rows.get(at).is_some_and(|r| r.serial == serial) {
            return Some(at);
        }
        self.rows.iter().position(|r| r.serial == serial)
    }

    /// Whether nothing is at the row's place: the record of an unlisted row.
    pub fn is_hole(&self, row: usize) -> bool {
        let r = &self.rows[row];
        self.spec.hole.map_or_else(|| r.record.iter().all(|&b| b == 0), |h| r.record == h)
            && r.list.is_empty()
            && r.lead.iter().all(Vec::is_empty)
    }

    // ---- fields

    /// The field a script names, by its script name or by the layout's in any letter case.
    pub fn find_name(&self, name: &str) -> Option<(FieldId, &Name)> {
        let by_layout = self.names.iter().position(|n| n.layout.eq_ignore_ascii_case(name));
        let at = by_layout.or_else(|| self.names.iter().position(|n| n.script == name))?;
        Some((FieldId(at), &self.names[at]))
    }

    pub fn name_at(&self, field: FieldId) -> &Name {
        &self.names[field.0]
    }

    /// The table whose rows the field's numbers name.
    pub fn named_table(&self, field: FieldId) -> Option<&'static str> {
        let Name { layout, slot, .. } = &self.names[field.0];
        let layout = if matches!(slot, Slot::List) { "@list" } else { *layout };
        self.spec.find_ref(layout).map(|r| r.table)
    }

    fn number_type(&self, field: FieldId) -> Option<Type> {
        match self.names[field.0].slot {
            Slot::Lead { .. } => None,
            Slot::Record(f) => Some(f.ty).filter(|ty| *ty != Type::Str),
            Slot::List if self.spec.list_signed => Some(Type::S32),
            Slot::List => Some(Type::U32),
        }
    }

    /// Whether the field's values may be rows' numbers: whole ones, and not those of strings.
    pub fn takes_rows(&self, field: FieldId) -> bool {
        let whole = |ty| !matches!(ty, Type::F32 | Type::PairF32);
        self.number_type(field).is_some_and(whole) && !holds_string_id(self.names[field.0].layout)
    }

    /// The number by which the field, one that names a row, names none.
    pub fn no_row(&self, field: FieldId) -> f64 {
        if self.number_type(field) == Some(Type::U32) {
            f64::from(u32::MAX)
        } else {
            -1.0
        }
    }

    /// How many values the field holds.
    pub fn count(&self, row: usize, field: FieldId) -> usize {
        match self.names[field.0].slot {
            Slot::Lead { count, .. } => count,
            Slot::List => self.rows[row].list.len(),
            Slot::Record(f) => match f.ty {
                Type::Str => 1,
                Type::PairF32 => 2 * f.count as usize,
                _ => f.count as usize,
            },
        }
    }

    fn check_place(&self, row: usize, field: FieldId, k: usize) -> Result<(), String> {
        let count = self.count(row, field);
        if k < count {
            return Ok(());
        }
        Err(format!("{} has {count} value(s), there is no {}.", self.names[field.0].script, k as i64 + 1))
    }

    pub fn get(&self, row: usize, field: FieldId, k: usize) -> Result<Value, String> {
        self.check_place(row, field, k)?;
        let r = &self.rows[row];
        Ok(match self.names[field.0].slot {
            Slot::Lead { first, stride, .. } => Value::Text(r.lead[first + stride * k].clone()),
            Slot::List if self.spec.list_signed => Value::Number(r.list[k] as i32 as f64),
            Slot::List => Value::Number(r.list[k] as f64),
            Slot::Record(f) if f.ty == Type::Str => {
                Value::Text(text_of(&r.record[f.offset as usize..][..f.count as usize]).to_vec())
            }
            Slot::Record(f) => Value::Number(read_number(&r.record, f, k)),
        })
    }

    pub fn set(&mut self, row: usize, field: FieldId, k: usize, value: &Value) -> Result<(), String> {
        self.check_place(row, field, k)?;
        let Name { script: what, slot, layout } = &self.names[field.0];
        let (slot, number_type) = (*slot, self.number_type(field));
        let r = &mut self.rows[row];
        match (slot, value) {
            (Slot::Lead { first, stride, .. }, Value::Text(text)) => r.lead[first + stride * k] = text.clone(),
            (Slot::Record(f), Value::Text(text)) if f.ty == Type::Str => {
                let room = &mut r.record[f.offset as usize..][..f.count as usize];
                if text.len() >= room.len() {
                    return Err(format!("{what} holds at most {} bytes", room.len() - 1));
                }
                room.fill(0);
                room[..text.len()].copy_from_slice(text);
            }
            (Slot::Lead { .. }, _) => return Err(format!("{what} takes a text")),
            (Slot::Record(f), _) if f.ty == Type::Str => return Err(format!("{what} takes a text")),
            (_, Value::Text(_)) => return Err(format!("{what} takes a number")),
            (_, Value::Number(v)) => {
                let ty = number_type.expect("the texts are told from the numbers above");
                match whole_limits(ty) {
                    Some((low, high)) if v.trunc() != *v || *v < low || *v > high => {
                        return Err(format!("{what} takes a whole number from {low} to {high}, not {v}"));
                    }
                    None if !(*v as f32).is_finite() => {
                        return Err(format!("{what} takes a number a 32-bit float holds, not {v}"));
                    }
                    _ => {}
                }
                if let Some(least) = self.spec.least_of(layout).filter(|&least| *v < f64::from(least)) {
                    let name = r.id.as_deref().map(String::from_utf8_lossy);
                    let of = name.map_or_else(|| format!("the new row {row}"), |id| id.into_owned());
                    return Err(format!("{what} of {of} ({}) is at least {least}, not {v}", self.spec.name));
                }
                match slot {
                    Slot::Record(f) => write_number(&mut r.record, f, k, *v),
                    _ => r.list[k] = *v as i64 as u32,
                }
            }
        }
        self.changed |= !self.rows[row].is_screen;
        Ok(())
    }

    /// The trailing list given whole; left as it was when a value does not fit.
    pub fn set_list(&mut self, row: usize, field: FieldId, values: &[f64]) -> Result<(), String> {
        let new = vec![0; values.len()];
        let old = std::mem::replace(&mut self.rows[row].list, new);
        for (k, v) in values.iter().enumerate() {
            if let Err(e) = self.set(row, field, k, &Value::Number(*v)) {
                self.rows[row].list = old;
                return Err(e);
            }
        }
        self.changed |= !self.rows[row].is_screen;
        Ok(())
    }

    /// A one-value number field of the record, by the layout's name.
    pub fn number(&self, row: usize, layout: &str) -> i64 {
        self.spec.find_field(layout).map_or(0, |f| read_number(&self.rows[row].record, f, 0) as i64)
    }

    /// Writes a whole number the caller knows to fit.
    pub fn set_number(&mut self, row: usize, layout: &str, v: i64) {
        if let Some(f) = self.spec.find_field(layout) {
            write_number(&mut self.rows[row].record, f, 0, v as f64);
            self.changed |= !self.rows[row].is_screen;
        }
    }

    /// Copies the named fields of the row `from` to the row `to`.
    pub fn copy_fields(&mut self, to: usize, from: usize, fields: &[&str]) {
        for f in fields.iter().filter_map(|name| self.spec.find_field(name)) {
            let at = f.offset as usize..f.offset as usize + f.ty.size() * f.count as usize;
            let bytes = self.rows[from].record[at.clone()].to_vec();
            self.rows[to].record[at].copy_from_slice(&bytes);
        }
        self.changed |= !self.rows[to].is_screen;
    }

    // ---- rows

    /// The field a row's own name is in: its label or its name, where the table's rows carry one.
    pub fn name_field(&self) -> Option<&'static Field> {
        let named = |n| self.spec.find_field(n).filter(|f| f.ty == Type::Str);
        named("label").or_else(|| named("mName"))
    }

    /// The row's own name; its fixed name or `#<place>` when it has none.
    pub fn row_name(&self, row: usize) -> String {
        for name in ["label", "mName"] {
            if let Some(f) = self.spec.find_field(name).filter(|f| f.ty == Type::Str) {
                let text = text_of(&self.rows[row].record[f.offset as usize..][..f.count as usize]);
                if !text.is_empty() {
                    return String::from_utf8_lossy(text).into_owned();
                }
            }
        }
        let fixed = self.spec.row_names.iter().find(|n| n.row as usize == row);
        fixed.map_or_else(|| format!("#{row}"), |n| n.name.to_string())
    }

    /// The first row of a name (letter case ignored), the row at the place `#<n>`, or the one whose id in the table's
    /// text is `@<id>`.
    pub fn find_row(&self, name: &str) -> Option<usize> {
        if let Some(place) = name.strip_prefix('#') {
            return place.parse().ok().filter(|&n| n < self.rows.len());
        }
        let named = (0..self.rows.len()).find(|&i| self.row_name(i).eq_ignore_ascii_case(name));
        named.or_else(|| {
            let id = name.strip_prefix('@')?;
            self.rows.iter().position(|r| r.id.as_deref() == Some(id.as_bytes()))
        })
    }

    /// The number that other tables name the row by: a technology's or an epoch's id, any other row's place.
    pub fn row_number(&self, row: usize) -> i64 {
        if self.is_tech_tree() {
            self.number(row, "mID")
        } else {
            row as i64
        }
    }

    fn fresh(&mut self, row: &Row, is_epoch: bool) -> Row {
        self.next_serial += 1;
        self.changed = true;
        Row { serial: Serial(self.next_serial - 1), is_epoch, id: None, ..row.clone() }
    }

    /// A copy of the row at the table's end (a technology: at the end of its epoch's) -> its place.
    pub fn add_row(&mut self, from: usize) -> usize {
        let row = self.fresh(&self.rows[from].clone(), false);
        let at = if self.is_tech_tree() { self.group_end(from) } else { self.rows.len() };
        self.rows.insert(at, row);
        at
    }

    /// The one row of a table whose rows are all gone, with nothing in it -> its place.
    pub fn add_first_row(&mut self) -> usize {
        let empty = Row {
            serial: Serial(0),
            record: vec![0; self.spec.record.size as usize],
            lead: vec![Vec::new(); self.spec.lead.len()],
            list: Vec::new(),
            is_epoch: false,
            id: None,
            text: None,
            no_epoch: None,
            is_screen: false,
        };
        let row = self.fresh(&empty, false);
        self.rows.push(row);
        self.rows.len() - 1
    }

    /// A new epoch at the table's end, a copy of the epoch `from`'s own row, with no technologies -> its place.
    pub fn add_epoch(&mut self, from: usize) -> usize {
        let row = self.fresh(&self.rows[from].clone(), true);
        self.rows.push(row);
        self.rows.len() - 1
    }

    /// Takes a row out. In a table with a record for the places without a row, the rows after it keep their places.
    pub fn remove_row(&mut self, row: usize) {
        let changed = self.changed || !self.rows[row].is_screen;
        if let Some(hole) = self.spec.hole {
            let mut empty = self.fresh(&self.rows[row].clone(), false);
            empty.record = hole.to_vec();
            empty.lead.iter_mut().for_each(Vec::clear);
            empty.list.clear();
            empty.text = None;
            self.rows[row] = empty;
        } else {
            self.rows.remove(row);
        }
        self.changed = changed;
    }

    /// The row that heads the technology's group: its epoch's own.
    pub fn group_head(&self, row: usize) -> usize {
        (0..=row).rev().find(|&i| self.rows[i].is_epoch).unwrap_or(0)
    }

    /// The place after the last row of the group that `row` is in.
    pub fn group_end(&self, row: usize) -> usize {
        (row + 1..self.rows.len()).find(|&i| self.rows[i].is_epoch).unwrap_or(self.rows.len())
    }

    /// Moves a technology to the end of the epoch at `head`'s -> its new place. Its old place stays, empty, so that
    /// the technologies after it keep theirs.
    pub fn move_to_group(&mut self, row: usize, head: usize) -> usize {
        let moved = self.rows[row].clone();
        self.remove_row(row);
        let at = self.group_end(head);
        self.rows.insert(at, moved);
        at
    }

    pub fn epochs(&self) -> impl Iterator<Item = usize> + '_ {
        (0..self.rows.len()).filter(|&i| self.rows[i].is_epoch)
    }

    /// The id a new technology of the epoch at `head` takes: the next after its last, and one that no other has.
    pub fn free_technology_id(&self, head: usize) -> i64 {
        let ids =
            |rows: std::ops::Range<usize>| rows.filter(|&i| !self.rows[i].is_epoch).map(|i| self.number(i, "mID"));
        let taken: std::collections::BTreeSet<i64> = ids(0..self.rows.len()).collect();
        let last = ids(head..self.group_end(head)).max().map_or(0, |id| id + 1);
        (last.max(self.number(head, "mFirstNodeID"))..).find(|id| !taken.contains(id)).unwrap_or(last)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ee_data::spec::table;

    #[test]
    fn script_names() {
        for (layout, name) in [
            ("mIronCost", "iron_cost"),
            ("mNameID", "name_id"),
            ("mCost2", "cost2"),
            ("_mAIScriptName", "ai_script_name"),
            ("label", "label"),
            ("mU08", "u08"),
            ("m3DModel", "3_d_model"),
            ("mCanUpgradeAreaEffect", "can_upgrade_area_effect"),
            ("max", "max"),
        ] {
            assert_eq!(script_name(layout), name, "{layout}");
        }
    }

    #[test]
    fn string_fields() {
        for name in ["mNameStringID", "mStringTableBegin", "mNameID", "mEraNameID"] {
            assert!(holds_string_id(name), "{name}");
        }
        for name in ["mID", "NameID", "mName", "mGraphicID"] {
            assert!(!holds_string_id(name), "{name}");
        }
    }

    /// A dbworld table of `n` rows of zeros.
    fn world(n: u32) -> ModTable {
        let t = table("dbworld");
        let mut data = n.to_le_bytes().to_vec();
        data.resize(4 + n as usize * t.record.size as usize, 0);
        ModTable::load(t, &data).unwrap()
    }

    #[test]
    fn bytes_go_out_as_they_came_in_and_other_lengths_do_not_load() {
        let t = world(3);
        let data = t.save();
        assert_eq!(ModTable::load(t.spec, &data).unwrap().save(), data);
        assert!(ModTable::load(t.spec, &data[1..]).is_none());
        assert!(ModTable::load(t.spec, &[&data[..], &[0]].concat()).is_none());
    }

    #[test]
    fn a_value_out_of_its_type_s_range_is_refused_and_changes_nothing() {
        let mut t = world(2);
        let (whole, _) = t.find_name("long_value").unwrap();
        let (float, _) = t.find_name("mfloatvalue").unwrap();
        for bad in [0.5, 2147483648.0, f64::NAN, f64::INFINITY] {
            assert!(t.set(0, whole, 0, &Value::Number(bad)).is_err(), "{bad}");
        }
        assert!(t.set(0, float, 0, &Value::Number(1e300)).is_err());
        assert!(t.set(0, whole, 0, &Value::Text(b"7".to_vec())).is_err());
        assert!(t.set(0, whole, 1, &Value::Number(7.0)).unwrap_err().contains("there is no 2"));
        assert!(!t.changed);
        t.set(1, whole, 0, &Value::Number(-7.0)).unwrap();
        t.set(1, float, 0, &Value::Number(0.1)).unwrap();
        assert_eq!(t.get(1, whole, 0), Ok(Value::Number(-7.0)));
        assert_eq!(t.get(1, float, 0), Ok(Value::Number(0.1f32 as f64)));
    }

    #[test]
    fn a_class_keeps_at_least_one_tile() {
        let classes = table("dbobjects");
        let mut data = 1u32.to_le_bytes().to_vec();
        data.resize(4 + classes.record.size as usize, 0);
        let mut t = ModTable::load(classes, &data).unwrap();
        t.rows[0].id = Some(Bytes::from(b"farm".to_vec()));
        let (size, _) = t.find_name("tile_size").unwrap();
        t.set(0, size, 0, &Value::Number(3.0)).unwrap();
        let why = t.set(0, size, 0, &Value::Number(0.0)).unwrap_err();
        assert_eq!(why, "tile_size of farm (dbobjects) is at least 1, not 0");
        assert_eq!(t.get(0, size, 0), Ok(Value::Number(3.0)));
        let new = t.add_row(0);
        assert!(t.set(new, size, 0, &Value::Number(-1.0)).unwrap_err().contains("the new row 1"));
    }

    #[test]
    fn a_serial_finds_its_row_wherever_it_is() {
        let mut t = world(3);
        let last = t.rows[2].serial;
        let added = t.add_row(0);
        assert_eq!(added, 3);
        let new = t.rows[added].serial;
        t.remove_row(0);
        assert_eq!((t.find_serial(last), t.find_serial(new), t.find_serial(Serial(0))), (Some(1), Some(2), None));
    }
}
