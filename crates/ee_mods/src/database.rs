//! The db tables as the running mods have left them: each is read when a script first asks for it.

use crate::rules::Document;
use crate::table::{ModTable, Row, Serial};
use ee_data::content::{Content, Index, Reader};
use ee_data::node::{Kind, Node};
use ee_data::spec::{table, Container, Table};
use std::collections::BTreeMap;
use std::sync::Arc;

/// The game's own texts, by table or document name.
pub type Source = Arc<dyn Fn(&str) -> Option<Vec<u8>> + Send + Sync>;

pub const TECH_TREE: &str = "dbtechtree";
pub const UNITS: &str = "dbobjects";

pub struct Database {
    content: Content,
    source: Source,
    pub tables: BTreeMap<&'static str, ModTable>,
    /// The rules documents that scripts have read, by name.
    pub rules: BTreeMap<&'static str, Document>,
    /// What a changed rules document is checked over: the ids of the tables' rows as they are then.
    pub checks: Content,
}

/// What a failed mod's scripts changed is undone with this.
#[derive(Clone)]
pub struct Snapshot {
    tables: BTreeMap<&'static str, ModTable>,
    rules: BTreeMap<&'static str, Document>,
}

pub fn failure_text(e: &ee_data::text::Failure) -> String {
    String::from_utf8_lossy(&e.text).into_owned()
}

/// Where the epoch at row `head` leads: the number of the epoch after it. The chain's last names itself or none.
fn next_of(tree: &ModTable, head: usize) -> i64 {
    tree.number(head, "mNextEpoch")
}

/// The epoch's row for its number.
pub fn epoch_row(tree: &ModTable, number: i64) -> Option<usize> {
    let row = tree.epochs().find(|&i| tree.number(i, "mID") == number);
    row
}

/// The epoch whose next is the epoch of that number.
pub fn epoch_before(tree: &ModTable, number: i64) -> Option<usize> {
    let row = tree.epochs().find(|&i| next_of(tree, i) == number && tree.number(i, "mID") != number);
    row
}

/// An epoch's internal name: its label without a leading "Epoch ", in lower case, with an underscore between words.
pub fn epoch_name(label: &str) -> String {
    let start = label.get(..6).filter(|s| s.eq_ignore_ascii_case("Epoch ") && label.len() > 6);
    crate::emit::words(&label[start.map_or(0, str::len)..])
}

impl Database {
    pub fn new(source: &Source) -> Database {
        let content = || Content::new(reader(source));
        let (tables, rules) = (BTreeMap::new(), BTreeMap::new());
        Database { content: content(), source: source.clone(), tables, rules, checks: content() }
    }

    pub fn snapshot(&self) -> Snapshot {
        Snapshot { tables: self.tables.clone(), rules: self.rules.clone() }
    }

    /// The tables as they were, but for those only read since, which need no second read.
    pub fn restore(&mut self, snapshot: Snapshot) {
        let mut tables = snapshot.tables;
        for (name, t) in std::mem::take(&mut self.tables) {
            if !t.changed {
                tables.entry(name).or_insert(t);
            }
        }
        self.tables = tables;
        self.rules = snapshot.rules;
        self.checks = Content::new(reader(&self.source));
    }

    /// The tables and rules documents marked as changed, whose marks go: what is marked after this, the next mod changed.
    pub fn take_changed(&mut self) -> Vec<&'static str> {
        let tables = self.tables.iter_mut().map(|(name, t)| (*name, &mut t.changed));
        let marks = tables.chain(self.rules.iter_mut().map(|(name, d)| (*name, &mut d.changed)));
        marks.filter_map(|(name, changed)| std::mem::take(changed).then_some(name)).collect()
    }

    pub fn add_changed(&mut self, names: &[&'static str]) {
        for name in names {
            let table = self.tables.get_mut(name).map(|t| &mut t.changed);
            let changed = table.or_else(|| self.rules.get_mut(name).map(|d| &mut d.changed));
            *changed.expect("what is changed is read") = true;
        }
    }

    /// Takes the rows that mods' screens are made from out of the tables, which the game then reads without them.
    pub fn take_screen_rows(&mut self) -> Vec<(&'static str, Vec<Row>)> {
        let of_table =
            |(name, t): (&&'static str, &mut ModTable)| (*name, t.rows.extract_if(.., |r| r.is_screen).collect());
        self.tables.iter_mut().map(of_table).filter(|(_, rows): &(_, Vec<Row>)| !rows.is_empty()).collect()
    }

    /// Puts them at their tables' ends, for the handlers that name them.
    pub fn put_screen_rows(&mut self, taken: Vec<(&'static str, Vec<Row>)>) {
        for (name, rows) in taken {
            self.tables.get_mut(name).expect("they came from it").rows.extend(rows);
        }
    }

    /// The ids of a table's rows in the game's own text.
    pub fn ids(&mut self, name: &str) -> Result<Arc<Index>, String> {
        self.content.ids(name).map_err(|e| failure_text(&e))
    }

    /// Reads the table unless a script has already.
    pub fn open(&mut self, name: &'static str) -> Result<&mut ModTable, String> {
        if !self.tables.contains_key(name) {
            let loaded = self.load(table(name)).map_err(|e| format!("the table {name} cannot be read: {e}"))?;
            self.tables.insert(name, loaded);
        }
        Ok(self.tables.get_mut(name).expect("just read"))
    }

    fn load(&mut self, spec: &'static Table) -> Result<ModTable, String> {
        let data = self.content.compile(spec).map_err(|e| failure_text(&e))?;
        let mut t = ModTable::load(spec, &data).ok_or("its bytes are not its form")?;
        let ids = self.ids(spec.name)?;
        if spec.container == Container::Techtree {
            let epochs = self.records("epochs")?;
            let mut number = 0;
            for i in 0..t.rows.len() {
                let key = if t.rows[i].is_epoch { number } else { t.number(i, "mID") };
                if t.rows[i].is_epoch {
                    t.rows[i].text = epochs.get(number as usize).cloned();
                    number += 1;
                } else if t.is_hole(i) {
                    continue;
                }
                t.rows[i].id = ids.ids.get(&key).cloned();
            }
        } else {
            for (key, id) in &ids.ids {
                let row = usize::try_from(*key).ok().and_then(|k| t.rows.get_mut(k)).ok_or("an id past its rows")?;
                row.id = Some(id.clone());
            }
            if spec.yaml {
                self.attach_texts(&mut t)?;
            }
        }
        Ok(t)
    }

    /// The mappings of a YAML table's records, in the file's order.
    pub fn records(&mut self, name: &str) -> Result<Vec<Arc<Node>>, String> {
        let text = self.content.read_text(name).ok_or_else(|| format!("{name} has no text"))?;
        let mut doc = ee_data::text::parse_yaml(&text).map_err(|e| failure_text(&e))?;
        let at = doc.keys.iter().position(|k| k.as_ref() == b"records").ok_or_else(|| format!("{name}: no records"))?;
        Ok(std::mem::take(&mut doc.items[at].items).into_iter().map(Arc::new).collect())
    }

    fn attach_texts(&mut self, t: &mut ModTable) -> Result<(), String> {
        let places: BTreeMap<_, _> = t.rows.iter().enumerate().filter_map(|(i, r)| Some((r.id.clone()?, i))).collect();
        for record in self.records(t.spec.name)? {
            let id = record.find(b"id").filter(|id| id.kind == Kind::Scalar);
            if let Some(place) = id.and_then(|id| places.get(&id.text)) {
                t.rows[*place].text = Some(record);
            }
        }
        Ok(())
    }

    /// One of the game's rules documents.
    pub fn document(&mut self, name: &str) -> Result<Option<Node>, String> {
        self.content.document(name).map_err(|e| failure_text(&e))
    }

    /// The civilization attributes' levels by id (civbuilder.yaml), which dbcivilization's text names them by.
    pub fn attributes(&mut self) -> Result<BTreeMap<Vec<u8>, i64>, String> {
        let listed = self.rules("civbuilder")?.node.find(b"attributes").map_or(&[][..], |l| &l.items);
        let level = |a: &Node| std::str::from_utf8(&a.find(b"level")?.text).ok()?.trim().parse().ok();
        Ok(listed.iter().filter_map(|a| Some((a.find(b"id")?.text.to_vec(), level(a)?))).collect())
    }

    pub fn tech_tree(&mut self) -> Result<&mut ModTable, String> {
        self.open(TECH_TREE)
    }

    // ---- the epochs' chain

    /// The first epoch's row: the one no other leads to. An epoch out of the chain is such a one too, but it leads to
    /// none.
    fn first_epoch(tree: &ModTable) -> Option<usize> {
        let heads = || tree.epochs().filter(|&i| epoch_before(tree, tree.number(i, "mID")).is_none());
        let leads =
            |i: &usize| next_of(tree, *i) != tree.number(*i, "mID") && epoch_row(tree, next_of(tree, *i)).is_some();
        heads().find(leads).or_else(|| heads().next())
    }

    /// Whether an epoch stands alone, as `unlink_epoch` leaves it.
    fn is_unlinked(tree: &ModTable, row: usize) -> bool {
        let number = tree.number(row, "mID");
        next_of(tree, row) == number && epoch_before(tree, number).is_none()
    }

    /// Takes the epoch out of the chain: what led to it leads to what it led to, and its own next is itself.
    pub fn unlink_epoch(&mut self, epoch: Serial) -> Result<(), String> {
        let tree = self.tech_tree()?;
        let row = tree.find_serial(epoch).ok_or("the epoch was removed")?;
        let (number, next) = (tree.number(row, "mID"), next_of(tree, row));
        if let Some(before) = epoch_before(tree, number) {
            let next = if next == number { tree.number(before, "mID") } else { next };
            tree.set_number(before, "mNextEpoch", next);
        }
        tree.set_number(row, "mNextEpoch", number);
        Ok(())
    }

    /// Puts the epoch into the chain right after or right before another.
    pub fn place_epoch(&mut self, epoch: Serial, other: Serial, after: bool) -> Result<(), String> {
        if epoch == other {
            return Err("an epoch is not put after or before itself".to_string());
        }
        self.unlink_epoch(epoch)?;
        let tree = self.tech_tree()?;
        let find = |t: &ModTable, s| t.find_serial(s).ok_or("the epoch was removed");
        let (row, other_row) = (find(tree, epoch)?, find(tree, other)?);
        let (number, other_number) = (tree.number(row, "mID"), tree.number(other_row, "mID"));
        if after {
            let next = next_of(tree, other_row);
            tree.set_number(row, "mNextEpoch", if next == other_number { number } else { next });
            tree.set_number(other_row, "mNextEpoch", number);
        } else {
            let before = epoch_before(tree, other_number);
            tree.set_number(row, "mNextEpoch", other_number);
            if let Some(before) = before {
                tree.set_number(before, "mNextEpoch", number);
            }
        }
        Ok(())
    }

    /// The epochs' numbers in the chain's order. An epoch that `unlink_epoch` took out is left out of the game; an
    /// error when another is not in the chain.
    pub fn chain(tree: &ModTable) -> Result<Vec<i64>, String> {
        let mut chain = Vec::new();
        let mut at = Self::first_epoch(tree);
        while let Some(row) = at.filter(|&r| !chain.contains(&tree.number(r, "mID"))) {
            chain.push(tree.number(row, "mID"));
            at = epoch_row(tree, next_of(tree, row));
        }
        let lost = |&i: &usize| !chain.contains(&tree.number(i, "mID")) && !Self::is_unlinked(tree, i);
        let lost = tree.epochs().find(lost);
        match lost {
            None => Ok(chain),
            Some(row) => Err(format!(
                "the epoch {} is not in the epochs' order: epoch:remove() leaves one out",
                epoch_name(&tree.row_name(row))
            )),
        }
    }
}

pub fn reader(source: &Source) -> Reader {
    let source = source.clone();
    Box::new(move |name| source(name))
}

/// Whether a row is written: an empty one without an id is only its place.
pub fn listed(t: &ModTable, i: usize) -> bool {
    let Row { id, is_epoch, .. } = &t.rows[i];
    id.is_some() || *is_epoch || !t.is_hole(i)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn epoch_names() {
        for (label, name) in [
            ("Epoch Paleo", "paleo"),
            ("epoch Atomic - WW1", "atomic_ww1"),
            ("Neolithic", "neolithic"),
            ("Epoch ", "epoch"),
            ("Âge", "ge"),
        ] {
            assert_eq!(epoch_name(label), name, "{label}");
        }
    }
}
