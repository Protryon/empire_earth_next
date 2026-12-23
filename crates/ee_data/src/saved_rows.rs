//! The rows a saved game or a scenario refers to. The file holds the numbers of units, technologies and epochs, and a
//! number means something only with the tables it was written with: a mod adds rows, and an epoch's number is its place.
//! So the file also holds each number's id, and is loaded only where every id still has its number.

use std::collections::BTreeMap;

use crate::content::{Content, Index};
use crate::text::Failure;
use crate::traits::AddedCategory;

/// The tables whose row numbers the files hold.
const TABLES: [&str; 3] = ["epochs", "dbobjects", "dbtechtree"];

/// The ids of those tables' rows, by table and number.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Rows {
    /// The mods the simulation ran with, `Id Version` each.
    pub mods: Vec<String>,
    tables: BTreeMap<String, BTreeMap<i64, String>>,
}

impl Rows {
    /// The rows of the loaded tables.
    pub fn of(content: &mut Content) -> Result<Self, Failure> {
        let mut rows = Self::default();
        for table in TABLES {
            rows.insert(table, &*content.ids(table)?);
        }
        Ok(rows)
    }

    /// The upgrades that mods add to the civilization builder: a player's civilization is held by their numbers. (A
    /// file of a game without any says nothing of them.)
    pub fn add_upgrades(&mut self, categories: &[AddedCategory]) {
        if categories.is_empty() {
            return;
        }
        // (a category's place, from -1 down: a level is above 0)
        let places = categories.iter().enumerate().map(|(place, c)| (-1 - place as i64, c.id.clone()));
        let powers = categories.iter().flat_map(|c| &c.powers).map(|p| (i64::from(p.level), p.id.clone()));
        self.tables.insert("civbuilder".to_string(), places.chain(powers).collect());
    }

    fn insert(&mut self, table: &str, index: &Index) {
        let ids = index.ids.iter().map(|(number, id)| (*number, String::from_utf8_lossy(id).into_owned()));
        self.tables.insert(table.to_string(), ids.collect());
    }

    /// The mods (`+Id Version`), then one line a row under its table's name: `dbobjects`, then ` 32 citizen`.
    pub fn to_text(&self) -> String {
        let mut text: String = self.mods.iter().map(|name| format!("+{name}\n")).collect();
        for (table, rows) in &self.tables {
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
                rows.tables.get_mut(table?)?.insert(number.parse().ok()?, id.to_string());
            } else if let Some(name) = line.strip_prefix('+') {
                rows.mods.push(name.to_string());
            } else {
                rows.tables.insert(line.to_string(), BTreeMap::new());
                table = Some(line);
            }
        }
        Some(rows)
    }

    /// The file's mods that do not run `now`.
    pub fn missing_mods(&self, now: &Self) -> Vec<String> {
        self.mods.iter().filter(|m| !now.mods.contains(m)).cloned().collect()
    }

    /// The ids of a file's rows that have another number in the tables `now`, or are not there. Rows the tables have
    /// besides are no obstacle.
    pub fn misplaced<'a>(&'a self, now: &Self) -> Vec<&'a str> {
        let rows = self.tables.iter().flat_map(|(table, rows)| {
            let there = now.tables.get(table);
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
        let tables = tables.iter().map(|(table, rows)| (table.to_string(), ids(rows))).collect();
        Rows { mods: Vec::new(), tables }
    }

    #[test]
    fn a_mods_upgrades_keep_their_numbers() {
        use crate::traits::AddedPower;
        let of = |id: &str, levels: &[i32]| AddedCategory {
            id: id.to_string(),
            name: 1,
            powers: levels.iter().map(|&level| AddedPower { id: format!("{id}_{level}"), level, cost: 1 }).collect(),
        };
        let mut file = rows(&[]);
        file.add_upgrades(&[of("a", &[61, 62]), of("b", &[63])]);
        let kept = Rows::from_text(&file.to_text()).unwrap();
        assert_eq!(kept, file);
        let mut now = rows(&[]);
        now.add_upgrades(&[of("a", &[61]), of("b", &[62, 63])]);
        assert_eq!(kept.misplaced(&now), ["a_62"]);
        assert_eq!(kept.misplaced(&rows(&[])).len(), 5);
        assert_eq!(rows(&[]).misplaced(&kept).len(), 0);

        // (the player is told the mod's name, not the upgrades')
        file.mods = vec!["guards 1".into(), "other 2".into()];
        now.mods = vec!["other 2".into()];
        assert_eq!(file.missing_mods(&now), ["guards 1"]);
        assert_eq!(rows(&[]).missing_mods(&file).len(), 0);
    }

    #[test]
    fn the_games_tables_keep_through_text() {
        let db = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/db");
        let read =
            move |name: &str| ["csv", "yaml"].iter().find_map(|e| std::fs::read(db.join(format!("{name}.{e}"))).ok());
        let own = Rows::of(&mut Content::new(Box::new(read))).unwrap_or_else(|e| panic!("{:?}", e.text));
        assert_eq!(own.tables["epochs"][&14], "space_age");
        assert_eq!(own.tables["dbobjects"][&32], "citizen");
        assert_eq!(Rows::from_text(&own.to_text()), Some(own.clone()));
        assert!(own.misplaced(&own).is_empty());
        let modded = Rows { mods: vec!["extended.ages 0.3".into(), "other".into()], ..own.clone() };
        assert_eq!(Rows::from_text(&modded.to_text()), Some(modded));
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
