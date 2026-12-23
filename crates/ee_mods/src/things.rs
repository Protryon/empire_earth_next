//! What a script does to the things it names: reads and writes of their fields, blocks, new things, epochs. The rules
//! are OpenEE64's; each function gives the error a script sees. Nothing here touches Lua (`script` does).

use crate::civilizations::Declarations;
use crate::database::{epoch_name, epoch_row, Database, TECH_TREE, UNITS};
use crate::kinds::{word_of, Kind, KindId, TECHNOLOGY_COSTS, UNIT_STATS};
use crate::strings::Strings;
use crate::table::{holds_string_id, FieldId, ModTable, Serial, Slot, Value};

/// A row, by the kind it is a thing of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RowRef {
    pub kind: KindId,
    pub serial: Serial,
}

/// A script's value as it comes in.
#[derive(Clone, Debug, PartialEq)]
pub enum Arg {
    Nil,
    Bool(bool),
    Number(f64),
    Text(Vec<u8>),
    Table(Vec<(Key, Arg)>),
    Row(RowRef),
    /// A value no field takes: its type's name.
    Other(&'static str),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Key {
    Place(i64),
    Name(String),
    Other,
}

/// What a read of a field gives a script.
#[derive(Clone, Debug, PartialEq)]
pub enum Got {
    Nil,
    Value(Value),
    Numbers(Vec<i64>),
    Texts(Vec<String>),
    Row(RowRef),
    /// A field of several values, by its place among the table's fields.
    List(FieldId),
    Method(Method),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    Name,
    Index,
    Remove,
    EpochAfter,
    EpochBefore,
    EpochRemove,
}

/// A field a script names, once its own names (`epoch`, `prerequisites`, ...) are told from the record's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Target {
    Prerequisites,
    Epoch,
    Obsolete,
    Title,
    Next,
    PlaceMethod(Method),
    Roles,
    Field(FieldId),
}

pub type Done<T> = Result<T, String>;

pub const PREREQUISITES: [&str; 4] = ["mPrerequisite1", "mPrerequisite2", "mPrerequisite3", "mPrerequisite4"];
/// The fields that `epoch` stands for on a technology.
const TECH_EPOCH: [&str; 3] = ["mEpoch", "mAvailableWithEpoch", "mResearchedWithEpoch"];
/// The numbers an epoch keeps, which are the game's.
const EPOCH_NUMBERS: [&str; 5] = ["mID", "mNextEpoch", "mEpoch", "mObsoleteEpoch", "mFirstNodeID"];
/// The control types whose mStringTableBegin and mStringTableEnd are a number the control shows, not strings.
const NUMBER_CONTROLS: [i64; 6] = [5, 6, 0x14, 0x15, 0x18, 0x19];
pub const EPOCH_GIVEN: &str = "an epoch is given as itself, as ee.epochs.bronze";
const BASED_ON: &str = "based_on";
const STATS_OF: &str = "stats_of";
const COSTS_OF: &str = "costs_of";

impl Arg {
    pub fn type_name(&self) -> &'static str {
        match self {
            Arg::Nil => "nil",
            Arg::Bool(_) => "boolean",
            Arg::Number(_) => "number",
            Arg::Text(_) => "string",
            Arg::Table(_) => "table",
            Arg::Row(_) => "userdata",
            Arg::Other(name) => name,
        }
    }

    pub fn text(&self) -> Option<String> {
        if let Arg::Text(t) = self {
            Some(String::from_utf8_lossy(t).into_owned())
        } else {
            None
        }
    }

    /// The value as a field's.
    fn value(&self, title: &str, name: &str) -> Done<Value> {
        match self {
            Arg::Number(n) => Ok(Value::Number(*n)),
            Arg::Bool(b) => Ok(Value::Number(f64::from(u8::from(*b)))),
            Arg::Text(t) => Ok(Value::Text(t.clone())),
            _ => Err(format!("{title}: {name} is a number, true / false or a text, not a {}", self.type_name())),
        }
    }
}

/// The entries of a list given whole, `{ a, b, ... }`, in order; None when it has other entries.
pub fn whole_list(entries: &[(Key, Arg)]) -> Option<Vec<&Arg>> {
    let mut placed: Vec<(i64, &Arg)> = Vec::with_capacity(entries.len());
    for (key, value) in entries {
        let Key::Place(at) = key else { return None };
        placed.push((*at, value));
    }
    placed.sort_by_key(|(at, _)| *at);
    let in_order = placed.iter().enumerate().all(|(i, (at, _))| *at == i as i64 + 1);
    in_order.then(|| placed.into_iter().map(|(_, v)| v).collect())
}

fn kind_of(table: &str) -> KindId {
    KindId::of(table).expect("a kind of the table")
}

/// The game's tables and strings, as scripts change them.
pub struct Things {
    pub db: Database,
    pub strings: Strings,
    pub declared: Declarations,
}

impl Things {
    pub fn table(&mut self, kind: KindId) -> Done<&mut ModTable> {
        self.db.open(kind.get().table)
    }

    /// The row's table and its place now.
    pub fn at(&mut self, row: RowRef) -> Done<(&mut ModTable, usize)> {
        let t = self.table(row.kind)?;
        let place = t.find_serial(row.serial).ok_or_else(|| format!("{}: this row was removed", t.spec.name))?;
        Ok((t, place))
    }

    pub fn row_ref(&mut self, kind: KindId, place: usize) -> Done<RowRef> {
        Ok(RowRef { kind, serial: self.table(kind)?.rows[place].serial })
    }

    /// A thing as a message names it: `unit "Battleship"`.
    fn title(&mut self, row: RowRef) -> Done<String> {
        let (t, place) = self.at(row)?;
        Ok(format!("{} \"{}\"", row.kind.get().word, t.row_name(place)))
    }

    // ---- kinds

    pub fn find(&mut self, kind: KindId, name: &str) -> Done<Option<RowRef>> {
        let found = self.table(kind)?.find_row(name);
        found.map(|place| self.row_ref(kind, place)).transpose()
    }

    /// The row at a place and that place, for a walk over the rows as they stand when it reaches them. A walk that took
    /// out `last`, the row before, in a table that then moves the others up, goes on where that one was.
    pub fn row_at(&mut self, kind: KindId, place: usize, last: Option<Serial>) -> Done<Option<(usize, RowRef)>> {
        let t = self.table(kind)?;
        let before = place.checked_sub(1).and_then(|before| t.rows.get(before));
        let gone = |last: Serial| {
            t.spec.hole.is_none()
                && before.is_none_or(|row| row.serial != last)
                && !t.rows.iter().any(|row| row.serial == last)
        };
        let place = if last.is_some_and(gone) { place.saturating_sub(1) } else { place };
        let there = place < t.rows.len();
        there.then(|| self.row_ref(kind, place).map(|row| (place, row))).transpose()
    }

    pub fn row_name(&mut self, row: RowRef) -> Done<String> {
        let (t, place) = self.at(row)?;
        let name = t.row_name(place);
        Ok(if t.rows[place].is_epoch { epoch_name(&name) } else { name })
    }

    pub fn row_index(&mut self, row: RowRef) -> Done<usize> {
        self.at(row).map(|(_, place)| place)
    }

    pub fn remove(&mut self, row: RowRef) -> Done<()> {
        let (t, place) = self.at(row)?;
        t.remove_row(place);
        Ok(())
    }

    // ---- names

    /// The field `name` of a row (`epoch`: an epoch's own row); None when there is none.
    fn target(t: &ModTable, epoch: bool, name: &str) -> Option<Target> {
        let own = match name {
            "prerequisites" if t.is_tech_tree() => Some(Target::Prerequisites),
            "title" if epoch => Some(Target::Title),
            "next" if epoch => Some(Target::Next),
            "after" if epoch => Some(Target::PlaceMethod(Method::EpochAfter)),
            "before" if epoch => Some(Target::PlaceMethod(Method::EpochBefore)),
            "remove" if epoch => Some(Target::PlaceMethod(Method::EpochRemove)),
            "epoch" if t.is(UNITS) || (t.is_tech_tree() && !epoch) => Some(Target::Epoch),
            "obsolete" if t.is_tech_tree() && !epoch => Some(Target::Obsolete),
            "roles" if t.is(UNITS) => Some(Target::Roles),
            _ => None,
        };
        own.or_else(|| t.find_name(name).map(|(at, _)| Target::Field(at)))
    }

    /// Whether the field holds a string's id in this row.
    fn is_string(t: &ModTable, place: usize, layout: &str) -> bool {
        let shows_number = t.is("dbuicontrols")
            && matches!(layout, "mStringTableBegin" | "mStringTableEnd")
            && NUMBER_CONTROLS.contains(&t.number(place, "mControlType"));
        holds_string_id(layout) && !shows_number
    }

    // ---- reads

    pub fn get(&mut self, row: RowRef, name: &str) -> Done<Got> {
        let title = self.title(row)?;
        let (t, place) = self.at(row)?;
        let epoch = t.rows[place].is_epoch;
        let target = Self::target(t, epoch, name);
        let method = match name {
            "name" => Some(Method::Name),
            "index" => Some(Method::Index),
            "remove" => Some(Method::Remove),
            _ => None,
        };
        match (target, method) {
            (Some(Target::Field(at)), Some(_)) => {
                let layout = t.name_at(at).layout;
                return Err(format!(
                    "{title}: {name} is the thing's own {name}() and a field of the table: read the field by the \
                     layout's name, .{layout}"
                ));
            }
            (None, Some(method)) => return Ok(Got::Method(method)),
            _ => {}
        }
        let at = match target {
            None => return Err(format!("{title} has no field {name}")),
            Some(Target::PlaceMethod(m)) => return Ok(Got::Method(m)),
            Some(Target::Prerequisites) => {
                let ids = PREREQUISITES.iter().map(|f| t.number(place, f)).filter(|id| *id != 0);
                return Ok(Got::Numbers(ids.collect()));
            }
            Some(Target::Title) => return self.epoch_title(row).map(|t| Got::Value(Value::Text(t.into_bytes()))),
            Some(Target::Next) => {
                let (number, next) = (t.number(place, "mID"), t.number(place, "mNextEpoch"));
                return self.epoch_of(if next == number { -1 } else { next });
            }
            Some(Target::Epoch) if t.is(UNITS) => {
                // (the record counts from 1: 0 is no epoch)
                let number = t.number(place, "mEpoch") - 1;
                return self.epoch_of(number);
            }
            Some(Target::Epoch) => {
                if Self::has_no_epoch(t, place) {
                    return Ok(Got::Nil);
                }
                let head = t.group_head(place);
                return self.row_ref(row.kind, head).map(Got::Row);
            }
            Some(Target::Obsolete) => {
                let number = t.number(place, "mObsoleteEpoch");
                return self.epoch_of(number);
            }
            Some(Target::Roles) => return self.roles(row).map(Got::Texts),
            Some(Target::Field(at)) => at,
        };
        let layout = t.name_at(at).layout;
        if let Some(instead) = Self::instead(t, epoch, layout) {
            if epoch && EPOCH_NUMBERS.contains(&layout) {
                return Ok(Got::Nil); // (a walk over the rows goes on)
            }
            return Err(format!("{title}: read {instead}"));
        }
        if t.count(place, at) != 1 || matches!(t.name_at(at).slot, Slot::List) {
            return Ok(Got::List(at));
        }
        let value = t.get(place, at, 0).map_err(|e| format!("{title}: {e}"))?;
        if let Value::Number(id) = value {
            if id > 0.0 && Self::is_string(t, place, layout) {
                if let Some(key) = self.strings.key(id as i64) {
                    return Ok(Got::Value(Value::Text(key.as_bytes().to_vec())));
                }
            }
        }
        Ok(Got::Value(value))
    }

    /// The name that stands for a field of the record which a script does not reach itself.
    fn instead(t: &ModTable, epoch: bool, layout: &str) -> Option<&'static str> {
        if t.is(UNITS) {
            return (layout == "mEpoch").then_some("epoch, an epoch itself (or nil for none)");
        }
        if !t.is_tech_tree() {
            return None;
        }
        if PREREQUISITES.contains(&layout) {
            return Some("prerequisites, one list, { ... }");
        }
        if epoch {
            let own = EPOCH_NUMBERS.contains(&layout);
            return own.then_some("next; epoch:after(other) and epoch:before(other) set an epoch's place");
        }
        if TECH_EPOCH.contains(&layout) {
            return Some("epoch, an epoch itself (or nil for none)");
        }
        (layout == "mObsoleteEpoch").then_some("obsolete, an epoch itself (or nil for never)")
    }

    /// Whether the technology belongs to no epoch: no epoch makes it available outright or researches it.
    fn has_no_epoch(t: &ModTable, place: usize) -> bool {
        t.rows[place].no_epoch.unwrap_or_else(|| {
            t.number(place, "mResearchedWithEpoch") == 0 && PREREQUISITES.iter().all(|f| t.number(place, f) == 0)
        })
    }

    fn epoch_of(&mut self, number: i64) -> Done<Got> {
        let place = epoch_row(self.db.tech_tree()?, number);
        place.map_or(Ok(Got::Nil), |p| self.row_ref(kind_of(TECH_TREE), p).map(Got::Row))
    }

    // ---- writes

    /// A value for a field, or a list of them, with numbers for the rows it names. A field that names rows of another
    /// table takes a row itself, its name, or -1 for none also where it holds none as 4294967295; any other field of
    /// whole numbers takes a row for its number. What is none of these stays as it is, for the field to take or refuse.
    fn with_numbers(&mut self, row: RowRef, field: FieldId, value: &Arg, title: &str) -> Done<Arg> {
        if let Arg::Table(entries) = value {
            let numbered = entries.iter().map(|(key, v)| Ok((key.clone(), self.with_number(row, field, v, title)?)));
            return numbered.collect::<Done<_>>().map(Arg::Table);
        }
        self.with_number(row, field, value, title)
    }

    fn with_number(&mut self, row: RowRef, field: FieldId, value: &Arg, title: &str) -> Done<Arg> {
        let (t, _) = self.at(row)?;
        // (an epoch's number is counted in different ways: `epoch` and `obsolete` take it)
        let table = t.named_table(field).filter(|table| *table != "epochs");
        let name = &t.name_at(field).script;
        match (value, table) {
            (Arg::Row(other), _) if t.takes_rows(field) => {
                let (word, name) = (other.kind.get().word, name.clone());
                if let Some(table) = table.filter(|table| *table != other.kind.get().table) {
                    return Err(format!("{title}: {name}: a {word} where a {} belongs", word_of(table)));
                }
                let (t, place) = self.at(*other)?;
                Ok(Arg::Number(t.row_number(place) as f64))
            }
            (Arg::Text(_), Some(table)) => {
                let (name, other) = (name.clone(), value.text().unwrap_or_default());
                let t = self.db.open(table)?;
                let place = t.find_row(&other);
                let place =
                    place.ok_or_else(|| format!("{title}: {name}: there is no {} \"{other}\"", word_of(table)))?;
                Ok(Arg::Number(t.row_number(place) as f64))
            }
            (Arg::Number(-1.0), Some(_)) => Ok(Arg::Number(t.no_row(field))),
            _ => Ok(value.clone()),
        }
    }

    /// `thing.field = value`, and each field of a block.
    pub fn set(&mut self, row: RowRef, name: &str, value: &Arg) -> Done<()> {
        let title = self.title(row)?;
        self.set_titled(row, name, value, &title)
    }

    fn set_titled(&mut self, row: RowRef, name: &str, value: &Arg, title: &str) -> Done<()> {
        let (t, place) = self.at(row)?;
        let epoch = t.rows[place].is_epoch;
        let at = match Self::target(t, epoch, name) {
            None => return Err(format!("{title} has no field {name}")),
            Some(Target::Prerequisites) => return self.set_prerequisites(row, value, title),
            Some(Target::Title) => {
                let text = value.text().ok_or_else(|| format!("{title}: an epoch's title is a text"))?;
                return self.set_epoch_title(row, &text);
            }
            Some(Target::Epoch) => return self.set_epoch(row, value, title),
            Some(Target::Obsolete) => {
                let number = match value {
                    Arg::Nil => t.epochs().count() as i64,
                    _ => self.epoch_number(value).ok_or_else(|| format!("{title}: obsolete: {EPOCH_GIVEN}"))?,
                };
                let (t, place) = self.at(row)?;
                t.set_number(place, "mObsoleteEpoch", number);
                return Ok(());
            }
            Some(Target::Roles) => return self.set_roles(row, value, title),
            Some(Target::Next | Target::PlaceMethod(_)) => {
                return Err(format!(
                    "{title}: an epoch's place is set with epoch:after(other), epoch:before(other) or epoch:remove()"
                ));
            }
            Some(Target::Field(at)) => at,
        };
        let layout = t.name_at(at).layout;
        if let Some(instead) = Self::instead(t, epoch, layout) {
            return Err(format!("{title}: {name} is not written itself: use {instead}"));
        }
        if t.is_tech_tree() && layout == "mID" {
            // the game finds a technology by its id: two of one id would be one
            if let Arg::Number(id) = value {
                let other = (0..t.rows.len())
                    .find(|&i| i != place && *id != 0.0 && !t.rows[i].is_epoch && t.number(i, "mID") as f64 == *id);
                if let Some(other) = other {
                    let other = t.row_name(other);
                    return Err(format!("{title}: id {id} is {other}'s: a technology's id is its own"));
                }
            }
        }
        if t.is(UNITS) && layout == "mUnitType" {
            self.check_unit_type(row, value, title)?;
        }
        let value = &self.with_numbers(row, at, value, title)?;
        let (t, place) = self.at(row)?;
        if let Arg::Table(entries) = value {
            return Self::set_values(t, place, at, name, entries, title);
        }
        let count = t.count(place, at);
        if count != 1 || matches!(t.name_at(at).slot, Slot::List) {
            return Err(format!(
                "{title}: {name} holds {count} values: write them as a list, {name} = {{ ... }}, or one, \
                 {name}[1] = ..."
            ));
        }
        let mut value = value.value(title, name)?;
        if Self::is_string(t, place, layout) {
            value = self.string_value(value, title, name)?;
            self.check_string_run(row, layout, &value, title, name)?;
        }
        let (t, place) = self.at(row)?;
        t.set(place, at, 0, &value).map_err(|e| format!("{title}: {e}"))
    }

    /// A string's key as the number the record holds; a number is taken only when it is no string's (0 and below).
    fn string_value(&self, value: Value, title: &str, name: &str) -> Done<Value> {
        match value {
            Value::Text(key) => {
                let key = String::from_utf8_lossy(&key);
                let id = self.strings.find(&key).ok_or_else(|| {
                    format!(
                        "{title}: {name}: there is no string \"{key}\" (a mod's new string is given in its Strings \
                         file or with ee.text)"
                    )
                })?;
                Ok(Value::Number(id as f64))
            }
            Value::Number(id) => match self.strings.key(id as i64).filter(|_| id > 0.0) {
                Some(key) => Err(format!("{title}: {name} holds a string: write its key, \"{key}\", not its id")),
                None => Ok(value),
            },
        }
    }

    /// A control's strings from mStringTableBegin to mStringTableEnd go by number, so a run's ends are the game's
    /// own strings, in order.
    fn check_string_run(&mut self, row: RowRef, layout: &str, value: &Value, title: &str, name: &str) -> Done<()> {
        let (t, place) = self.at(row)?;
        let is_begin = layout == "mStringTableBegin";
        if !t.is("dbuicontrols") || !(is_begin || layout == "mStringTableEnd") {
            return Ok(());
        }
        let (begin, end) = (t.number(place, "mStringTableBegin"), t.number(place, "mStringTableEnd"));
        let Value::Number(id) = value else { return Ok(()) };
        let id = *id as i64;
        if if is_begin { end <= 0 || end == begin } else { id <= 0 || id == begin } {
            return Ok(()); // one string, no run
        }
        if self.strings.is_new(id) || (!is_begin && self.strings.is_new(begin)) {
            return Err(format!(
                "{title}: {name}: the control's strings string_table_begin .. string_table_end go by their places \
                 among the game's, and a mod's new string has none"
            ));
        }
        if !is_begin && id < begin {
            return Err(format!("{title}: {name}: the control's strings end before they begin"));
        }
        Ok(())
    }

    /// A field of several values given as a list. The trailing list is given whole. Of a field with a fixed number of
    /// values, each entry sets the value at its place and the others stay. Either way all of it is done or none.
    fn set_values(
        t: &mut ModTable,
        place: usize,
        at: FieldId,
        name: &str,
        list: &[(Key, Arg)],
        title: &str,
    ) -> Done<()> {
        if let Slot::List = t.name_at(at).slot {
            let whole =
                whole_list(list).ok_or(format!("{title}: {name} is a list given whole: {{ first, second }}"))?;
            let mut numbers = Vec::with_capacity(whole.len());
            for v in whole {
                let Arg::Number(n) = v else {
                    return Err(format!("{title}: {name} is a list of numbers, not of a {}", v.type_name()));
                };
                numbers.push(*n);
            }
            return t.set_list(place, at, &numbers).map_err(|e| format!("{title}: {e}"));
        }
        let count = t.count(place, at);
        if count == 1 {
            return Err(format!("{title}: {name} is one value, not a list"));
        }
        let mut values = Vec::with_capacity(list.len());
        for (key, v) in list {
            match key {
                Key::Place(k) if (1..=count as i64).contains(k) => {
                    values.push((*k as usize - 1, v.value(title, name)?))
                }
                _ => {
                    return Err(format!(
                        "{title}: {name} holds {count} values: a list of them has entries at the places 1 to {count}"
                    ))
                }
            }
        }
        let before = t.rows[place].clone();
        for (k, v) in &values {
            if let Err(e) = t.set(place, at, *k, v) {
                t.rows[place] = before;
                return Err(format!("{title}: {e}"));
            }
        }
        Ok(())
    }

    fn set_prerequisites(&mut self, row: RowRef, value: &Arg, title: &str) -> Done<()> {
        let Arg::Table(entries) = value else {
            return Err(format!("{title}: prerequisites is a list, {{ 3080, \"Bronze\" }}"));
        };
        let whole = whole_list(entries).ok_or_else(|| format!("{title}: prerequisites is a list given whole"))?;
        let (t, place) = self.at(row)?;
        let mut ids = Vec::with_capacity(whole.len());
        for v in whole {
            let id = match v {
                Arg::Text(_) => {
                    let name = v.text().unwrap_or_default();
                    let other = t.find_row(&name);
                    let other = other
                        .ok_or_else(|| format!("{title}: there is no technology \"{name}\" to be a prerequisite"))?;
                    t.number(other, "mID")
                }
                Arg::Number(id) if id.trunc() == *id && *id != 0.0 => *id as i64,
                _ => return Err(format!("{title}: a prerequisite is a technology's id or its name")),
            };
            // the game takes an epoch there for the technology's own, so it would never be met
            if !t.rows[place].is_epoch && epoch_row(t, id).is_some() {
                return Err(format!(
                    "{title}: {id} is an epoch, which is no prerequisite: a technology is available from its own \
                     epoch on (epoch = ee.epochs.bronze)"
                ));
            }
            ids.push(id);
        }
        if ids.len() > PREREQUISITES.len() {
            return Err(format!(
                "{title}: {} prerequisites: this game's technologies have {} at most",
                ids.len(),
                PREREQUISITES.len()
            ));
        }
        for (k, field) in PREREQUISITES.iter().enumerate() {
            t.set_number(place, field, ids.get(k).copied().unwrap_or(0));
        }
        Ok(())
    }

    /// The number of the epoch a script hands over.
    pub fn epoch_number(&mut self, value: &Arg) -> Option<i64> {
        let Arg::Row(row) = value else { return None };
        let (t, place) = self.at(*row).ok()?;
        t.rows[place].is_epoch.then(|| t.number(place, "mID"))
    }

    fn set_epoch(&mut self, row: RowRef, value: &Arg, title: &str) -> Done<()> {
        let number = match value {
            Arg::Nil => None,
            _ => Some(self.epoch_number(value).ok_or_else(|| format!("{title}: epoch: {EPOCH_GIVEN}"))?),
        };
        let (t, place) = self.at(row)?;
        if t.is(UNITS) {
            t.set_number(place, "mEpoch", number.map_or(0, |n| n + 1));
            return Ok(());
        }
        let had_none = Self::has_no_epoch(t, place);
        let place = match number.and_then(|n| epoch_row(t, n)) {
            Some(head) if head != t.group_head(place) => t.move_to_group(place, head),
            _ => place,
        };
        if let Some(n) = number {
            t.set_number(place, "mEpoch", n);
        }
        // the two flags by which the game knows it; one that had an epoch keeps its own
        if number.is_none() || had_none {
            for field in &TECH_EPOCH[1..] {
                t.set_number(place, field, i64::from(number.is_some()));
            }
        }
        t.rows[place].no_epoch = Some(number.is_none());
        Ok(())
    }

    // ---- lists

    pub fn list_len(&mut self, row: RowRef, field: FieldId) -> Done<usize> {
        self.at(row).map(|(t, place)| t.count(place, field))
    }

    pub fn list_get(&mut self, row: RowRef, field: FieldId, k: i64) -> Done<Value> {
        let title = self.title(row)?;
        let (t, place) = self.at(row)?;
        t.get(place, field, usize::try_from(k - 1).unwrap_or(usize::MAX)).map_err(|e| format!("{title}: {e}"))
    }

    pub fn list_set(&mut self, row: RowRef, field: FieldId, k: i64, value: &Arg) -> Done<()> {
        let title = self.title(row)?;
        let value = self.with_number(row, field, value, &title)?;
        let (t, place) = self.at(row)?;
        let value = value.value(&title, &t.name_at(field).script)?;
        t.set(place, field, usize::try_from(k - 1).unwrap_or(usize::MAX), &value).map_err(|e| format!("{title}: {e}"))
    }

    /// The number that a value of a list stands for.
    fn list_number(&mut self, row: RowRef, field: FieldId, value: &Arg, title: &str) -> Done<f64> {
        match self.with_number(row, field, value, title)? {
            Arg::Number(n) => Ok(n),
            _ => Err("a list's value is a number".to_string()),
        }
    }

    fn list_numbers(&mut self, row: RowRef, field: FieldId) -> Done<Vec<f64>> {
        let (t, place) = self.at(row)?;
        let mut values = Vec::with_capacity(t.count(place, field));
        for k in 0..t.count(place, field) {
            if let Value::Number(n) = t.get(place, field, k)? {
                values.push(n);
            }
        }
        Ok(values)
    }

    /// The first place that holds the value, counted from 1.
    pub fn list_find(&mut self, row: RowRef, field: FieldId, value: &Arg) -> Done<Option<usize>> {
        let title = self.title(row)?;
        let value = self.list_number(row, field, value, &title)?;
        Ok(self.list_numbers(row, field)?.iter().position(|v| *v == value).map(|at| at + 1))
    }

    /// Adds a value at the trailing list's end, or takes the first one equal to it out.
    pub fn list_change(&mut self, row: RowRef, field: FieldId, value: &Arg, append: bool) -> Done<()> {
        let title = self.title(row)?;
        let value = self.list_number(row, field, value, &title)?;
        let (t, _) = self.at(row)?;
        let name = t.name_at(field).script.clone();
        if !matches!(t.name_at(field).slot, Slot::List) {
            return Err(format!("{title}: {name} is not a list that grows"));
        }
        let mut values = self.list_numbers(row, field)?;
        if append {
            values.push(value);
        } else {
            let at = values.iter().position(|v| *v == value);
            values.remove(at.ok_or_else(|| format!("{title}: {name} does not hold that value"))?);
        }
        let (t, place) = self.at(row)?;
        t.set_list(place, field, &values).map_err(|e| format!("{title}: {e}"))
    }

    // ---- blocks

    /// A block's fields in the order they are set in, its `based_on` and the thing whose stats it takes. An error,
    /// before anything changes, at a name the thing has no field of, at two names of one field, and at the thing's
    /// own name.
    #[allow(clippy::type_complexity)] // three parts of one block, used at once by its two callers
    fn read_block<'a>(
        t: &ModTable,
        kind: &Kind,
        epoch: bool,
        block: &'a Arg,
        title: &str,
    ) -> Done<(Vec<(&'a str, &'a Arg)>, Option<&'a Arg>, Option<(&'static str, &'a Arg)>)> {
        let Arg::Table(entries) = block else {
            return Err(format!("{title}: a block is a table of fields, {{ name = value, ... }}"));
        };
        let (mut fields, mut based_on, mut stats) = (Vec::new(), None, None);
        for (key, value) in entries {
            let Key::Name(name) = key else {
                return Err(format!("{title}: a block's entries are name = value"));
            };
            match name.as_str() {
                BASED_ON => based_on = Some(value),
                STATS_OF if kind.table == UNITS => stats = Some((STATS_OF, value)),
                COSTS_OF if kind.table == TECH_TREE => stats = Some((COSTS_OF, value)),
                STATS_OF => return Err(format!("{title}: {STATS_OF} is a unit's")),
                COSTS_OF => return Err(format!("{title}: {COSTS_OF} is a technology's")),
                _ => fields.push((name.as_str(), value)),
            }
        }
        fields.sort_by_key(|(name, _)| *name);
        let mut targets: Vec<(Target, &str)> = Vec::with_capacity(fields.len());
        for (name, _) in &fields {
            let target = Self::target(t, epoch, name).ok_or_else(|| format!("{title}: no field {name}"))?;
            if let Target::Field(at) = target {
                if t.name_field().is_some_and(|f| f.name == t.name_at(at).layout) {
                    return Err(format!(
                        "{title}: a block does not set {name}, the thing's own name (the name the block is on)"
                    ));
                }
            }
            if let Some((_, other)) = targets.iter().find(|(o, _)| *o == target) {
                return Err(format!("{title}: {other} and {name} are one field"));
            }
            targets.push((target, name));
        }
        Ok((fields, based_on, stats))
    }

    /// The row an argument names: a thing of this kind, or its name.
    pub fn named(&mut self, kind: KindId, value: &Arg, what: &str) -> Done<usize> {
        let word = kind.get().word;
        match value {
            Arg::Row(row) if row.kind == kind => self.at(*row).map(|(_, place)| place),
            Arg::Row(row) => Err(format!("{what}: a {} where a {word} belongs", row.kind.get().word)),
            Arg::Text(_) => {
                let name = value.text().unwrap_or_default();
                let found = self.table(kind)?.find_row(&name);
                found.ok_or_else(|| format!("{what} = \"{name}\": there is no {word} of that name"))
            }
            _ => Err(format!("{what} is a {word}'s name")),
        }
    }

    fn apply(
        &mut self,
        row: RowRef,
        fields: &[(&str, &Arg)],
        stats: Option<(&'static str, &Arg)>,
        title: &str,
    ) -> Done<()> {
        if let Some((key, value)) = stats.filter(|(_, v)| **v != Arg::Nil) {
            let from = self.named(row.kind, value, &format!("{title}: {key}"))?;
            let (t, to) = self.at(row)?;
            if from == to {
                return Err(format!("{title}: {key} names the thing itself"));
            }
            t.copy_fields(to, from, if key == STATS_OF { UNIT_STATS } else { TECHNOLOGY_COSTS });
        }
        // (a unit's roles go by its unit type, which the block may set too)
        let (last, first): (Vec<_>, Vec<_>) = fields.iter().partition(|(name, _)| *name == "roles");
        first.into_iter().chain(last).try_for_each(|(name, value)| self.set_titled(row, name, value, title))
    }

    /// `unit "Battleship" { ... }` on a thing that is there.
    pub fn change(&mut self, row: RowRef, block: &Arg) -> Done<()> {
        let title = self.title(row)?;
        let (t, place) = self.at(row)?;
        let (fields, based_on, stats) = Self::read_block(t, row.kind.get(), t.rows[place].is_epoch, block, &title)?;
        if based_on.is_some() {
            return Err(format!("{title} is there already: a block that changes it has no {BASED_ON}"));
        }
        self.apply(row, &fields, stats, &title)
    }

    /// `unit "Space Fighter" { based_on = "F-15 Fighter", ... }` on a thing that is not: a copy of the thing it is
    /// based on, with the name given.
    pub fn make(&mut self, kind: KindId, name: &str, block: &Arg) -> Done<RowRef> {
        if let Some(row) = self.find(kind, name)? {
            return self.change(row, block).map(|()| row); // made since it was named
        }
        let word = kind.get().word;
        let title = format!("{word} \"{name}\"");
        let t = self.table(kind)?;
        let (fields, based_on, stats) = Self::read_block(t, kind.get(), false, block, &title)?;
        let Some(based_on) = based_on else {
            return Err(format!(
                "{title}: there is no {word} of that name (a new one says {BASED_ON} = \"the {word} it is a copy of\")"
            ));
        };
        let from = self.named(kind, based_on, &format!("{title}: {BASED_ON}"))?;
        let t = self.table(kind)?;
        if t.rows[from].is_epoch {
            return Err(format!("{title}: a new epoch is made with ee.epochs.add, not from a block"));
        }
        let name_field = t.name_field();
        if let Some(f) = name_field {
            if name.is_empty() || name.starts_with('#') {
                return Err(format!("{title}: a new thing's name is not empty and does not start with # (a place)"));
            }
            if name.len() >= f.count as usize {
                return Err(format!("{title}: a {word}'s name holds at most {} bytes", f.count - 1));
            }
        } else if name != format!("#{}", t.rows.len()) {
            let end = t.rows.len();
            return Err(format!(
                "{title}: a {word} has no name of its own: a new one is named by the place it takes, \"#{end}\""
            ));
        }
        let was_changed = t.changed;
        let from_id = t.number(from, "mID");
        let place = t.add_row(from);
        let row = RowRef { kind, serial: t.rows[place].serial };
        if let Some((at, _)) = name_field.and_then(|f| t.find_name(f.name)) {
            t.set(place, at, 0, &Value::Text(name.as_bytes().to_vec()))?;
        }
        if let Err(e) = self.apply(row, &fields, stats, &title) {
            // the half-made thing goes, as if it had never been
            let (t, place) = self.at(row)?;
            t.rows.remove(place);
            t.changed = was_changed;
            return Err(e);
        }
        let (t, place) = self.at(row)?;
        if t.is_tech_tree() && t.number(place, "mID") == from_id {
            // with its source's id the game would take the two for one
            let id = t.free_technology_id(t.group_head(place));
            t.set_number(place, "mID", id);
        }
        Ok(row)
    }

    // ---- epochs

    pub fn find_epoch(&mut self, name: &str) -> Done<RowRef> {
        let t = self.db.tech_tree()?;
        let place = t.epochs().find(|&i| epoch_name(&t.row_name(i)) == name);
        self.row_ref(kind_of(TECH_TREE), place.ok_or_else(|| format!("there is no epoch {name}"))?)
    }

    fn epoch_title(&mut self, row: RowRef) -> Done<String> {
        let name = self.row_name(row)?;
        let (t, place) = self.at(row)?;
        let id = t.number(place, "mTitleID");
        Ok(self.strings.text(id).unwrap_or(name))
    }

    /// The title an epoch is shown by is a string of its own, so that the game's string for it, which other texts
    /// may use, stays.
    fn set_epoch_title(&mut self, row: RowRef, title: &str) -> Done<()> {
        let key = format!("epoch_title_{}", self.row_name(row)?);
        let id = self.strings.set(&key, title, false).ok_or("no number is left for a new string")?;
        let (t, place) = self.at(row)?;
        t.set_number(place, "mTitleID", id);
        Ok(())
    }

    /// `ee.epochs.add(name, title, { after | before = epoch, from = epoch })`.
    pub fn add_epoch(&mut self, name: &str, title: &str, options: &Arg) -> Done<RowRef> {
        let t = self.db.tech_tree()?;
        if name.is_empty() || epoch_name(name) != name || !ee_data::text::is_id(name.as_bytes()) {
            return Err(format!(
                "an epoch's internal name is lower-case letters, digits and underscores, a letter first: \"{name}\" \
                 is not"
            ));
        }
        if t.epochs().any(|i| epoch_name(&t.row_name(i)) == name) {
            return Err(format!("there is an epoch {name} already"));
        }
        let label = t.name_field().map_or(0, |f| f.count as usize);
        if name.len() >= label {
            return Err(format!("an epoch's internal name holds at most {} bytes", label - 1));
        }
        let empty = Vec::new();
        let options = if let Arg::Table(entries) = options { entries } else { &empty };
        let mut given = |name: &str| -> Done<Option<RowRef>> {
            let Some((_, value)) = options.iter().find(|(k, _)| *k == Key::Name(name.to_string())) else {
                return Ok(None);
            };
            self.epoch_number(value).ok_or(EPOCH_GIVEN)?;
            Ok(if let Arg::Row(row) = value { Some(*row) } else { None })
        };
        let (after, before, from) = (given("after")?, given("before")?, given("from")?);
        let place = after.map(|row| (row, true)).or(before.map(|row| (row, false)));
        let t = self.db.tech_tree()?;
        let find = |t: &ModTable, row: RowRef| t.find_serial(row.serial).ok_or("the epoch was removed");
        let from = match (from, place) {
            (Some(from), _) => find(t, from)?,
            // the one whose place in the order it takes; the last epoch has none after it
            (None, Some((place, true))) => {
                let place = find(t, place)?;
                epoch_row(t, t.number(place, "mNextEpoch")).unwrap_or(place)
            }
            (None, Some((place, false))) => find(t, place)?,
            (None, None) => {
                return Err("a new epoch is made from another: { after = epoch }, { before = epoch } or \
                            { from = epoch }"
                    .to_string())
            }
        };
        let number = t.epochs().count() as i64;
        Self::move_never(t, number);
        let head = t.add_epoch(from);
        let (at, _) = t.find_name("label").ok_or("an epoch has no label")?;
        t.set(head, at, 0, &Value::Text(name.as_bytes().to_vec()))?;
        for (field, value) in [
            ("mID", number),
            ("mEpoch", number),
            ("mNextEpoch", number),
            ("mFirstNodeID", (number + 1) * 1000),
            ("mResearchedEvent", -1),
            ("mObsoleteEvent", -1),
        ] {
            t.set_number(head, field, value);
        }
        let row = RowRef { kind: kind_of(TECH_TREE), serial: t.rows[head].serial };
        self.set_epoch_title(row, title)?;
        if let Some((other, after)) = place {
            self.db.place_epoch(row.serial, other.serial, after)?;
        }
        Ok(row)
    }

    /// "Never" is the number past the last epoch's, which a new epoch is about to take: what held it holds the next.
    fn move_never(t: &mut ModTable, never: i64) {
        for i in 0..t.rows.len() {
            if t.number(i, "mObsoleteEpoch") == never && !t.is_hole(i) {
                t.set_number(i, "mObsoleteEpoch", never + 1);
            }
            if t.rows[i].is_epoch && t.number(i, "mNextEpoch") == never {
                t.set_number(i, "mNextEpoch", never + 1);
            }
        }
    }
}
