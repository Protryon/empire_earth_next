//! The rows a saved game or a scenario refers to. The file holds the numbers of units, technologies and epochs, and a
//! number means something only with the tables it was written with: a mod adds rows, and an epoch's number is its place.
//! So the file also holds each number's id, and is loaded only where every id still has its number.

use std::collections::BTreeMap;

use crate::content::{Content, Index};
use crate::text::Failure;

/// The tables whose row numbers the files hold.
const TABLES: [&str; 3] = ["epochs", "dbobjects", "dbtechtree"];

/// The ids of those tables' rows, by table and number.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Rows(BTreeMap<String, BTreeMap<i64, String>>);

impl Rows {
    /// The rows of the loaded tables.
    pub fn of(content: &mut Content) -> Result<Self, Failure> {
        let mut rows = Self::default();
        for table in TABLES {
            rows.insert(table, &*content.ids(table)?);
        }
        Ok(rows)
    }

    fn insert(&mut self, table: &str, index: &Index) {
        let ids = index.ids.iter().map(|(number, id)| (*number, String::from_utf8_lossy(id).into_owned()));
        self.0.insert(table.to_string(), ids.collect());
    }

    /// One line a row, under its table's name: `dbobjects`, then ` 32 citizen`.
    pub fn to_text(&self) -> String {
        let mut text = String::new();
        for (table, rows) in &self.0 {
            text += &format!("{table}\n");
            for (number, id) in rows {
                text += &format!(" {number} {id}\n");
            }
        }
        text
    }

    /// `None`: not a text [`Self::to_text`] wrote.
    pub fn from_text(text: &str) -> Option<Self> {
        let mut rows = Self::default();
        let mut table = None;
        for line in text.lines() {
            if let Some(row) = line.strip_prefix(' ') {
                let (number, id) = row.split_once(' ')?;
                rows.0.get_mut(table?)?.insert(number.parse().ok()?, id.to_string());
            } else {
                rows.0.insert(line.to_string(), BTreeMap::new());
                table = Some(line);
            }
        }
        Some(rows)
    }

    /// The ids of a file's rows that have another number in the tables `now`, or are not there. Rows the tables have
    /// besides are no obstacle.
    pub fn misplaced<'a>(&'a self, now: &Self) -> Vec<&'a str> {
        let rows = self.0.iter().flat_map(|(table, rows)| {
            let there = now.0.get(table);
            rows.iter().filter(move |(number, id)| there.and_then(|there| there.get(*number)) != Some(*id))
        });
        rows.map(|(_, id)| &id[..]).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(tables: &[(&str, &[(i64, &str)])]) -> Rows {
        let ids = |rows: &[(i64, &str)]| rows.iter().map(|(number, id)| (*number, id.to_string())).collect();
        Rows(tables.iter().map(|(table, rows)| (table.to_string(), ids(rows))).collect())
    }

    #[test]
    fn the_games_tables_keep_through_text() {
        let db = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/db");
        let read =
            move |name: &str| ["csv", "yaml"].iter().find_map(|e| std::fs::read(db.join(format!("{name}.{e}"))).ok());
        let own = Rows::of(&mut Content::new(Box::new(read))).unwrap_or_else(|e| panic!("{:?}", e.text));
        assert_eq!(own.0["epochs"][&14], "space_age");
        assert_eq!(own.0["dbobjects"][&32], "citizen");
        assert_eq!(Rows::from_text(&own.to_text()), Some(own.clone()));
        assert!(own.misplaced(&own).is_empty());
    }

    #[test]
    fn a_text_of_another_form_is_refused() {
        for text in [" 1 a", "epochs\n x a", "epochs\n 1"] {
            assert_eq!(Rows::from_text(text), None, "{text}");
        }
        assert_eq!(Rows::from_text(""), Some(Rows::default()));
    }

    #[test]
    fn an_added_row_is_no_obstacle_but_a_moved_or_missing_one_is() {
        let file = rows(&[("dbobjects", &[(1, "priest"), (32, "citizen")]), ("epochs", &[(0, "old"), (1, "new")])]);
        let more = rows(&[
            ("dbobjects", &[(1, "priest"), (32, "citizen"), (900, "bear")]),
            ("epochs", &[(0, "old"), (1, "new"), (2, "newest")]),
        ]);
        assert!(file.misplaced(&more).is_empty());
        assert_eq!(more.misplaced(&file), ["bear", "newest"]);
        let between = rows(&[("dbobjects", &[(1, "priest")]), ("epochs", &[(0, "old"), (1, "middle"), (2, "new")])]);
        assert_eq!(file.misplaced(&between), ["citizen", "new"]);
        assert_eq!(file.misplaced(&Rows::default()).len(), 4);
    }
}
