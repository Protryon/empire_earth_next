//! `ee.upgrade_line(old, new, { epoch, cost })`: a line of upgrades from one unit to another, made as the game's own
//! are. The buildings that train the old unit get a research; when it is done the new unit's technology is available,
//! the old one's obsolete, and every old unit a new one.

use crate::database::{epoch_row, Database, TECH_TREE, UNITS};
use crate::kinds::KindId;
use crate::table::{ModTable, Serial, Value};
use crate::things::{Arg, Done, Key, RowRef, Things, EPOCH_GIVEN, PREREQUISITES};

pub const BUTTONS: &str = "dbbuttons";
const EFFECTS: &str = "dbeffects";
const EVENTS: &str = "dbevents";
/// dbtechtree's costs, by the names scripts give them.
const COSTS: [(&str, &str); 5] =
    [("food", "mCost2"), ("wood", "mCost3"), ("stone", "mCost4"), ("gold", "mCost5"), ("iron", "mCost6")];
/// `mKind` of a technology that is researched.
const RESEARCH: i64 = 7;
/// `mKind` of an effect: the technology becomes available, becomes obsolete; one class's units become another's.
const SET_PREREQUISITE: i64 = 8;
const MAKE_OBSOLETE: i64 = 9;
const CONVERT_UNITS: i64 = 19;
/// How many buttons a building's panel has in a row: the slot above.
const SLOTS_PER_ROW: i64 = 16;
/// How many technologies a line adds to a building's list.
const ADDED: i64 = 2;

/// What a script asks for.
struct Line {
    old: usize,
    new: usize,
    epoch: Serial,
    costs: Option<[i64; COSTS.len()]>,
}

impl Things {
    /// -> the upgrade's technology.
    pub fn upgrade_line(&mut self, old: &Arg, new: &Arg, options: &Arg, log: &mut Vec<String>) -> Done<RowRef> {
        let what = "ee.upgrade_line(old, new, { epoch = ..., cost = { ... } })";
        let line = self.read_line(old, new, options, what)?;
        let units = self.db.open(UNITS)?;
        let title = format!("ee.upgrade_line(\"{}\", \"{}\")", units.row_name(line.old), units.row_name(line.new));
        self.make_line(&line, &title, log).map_err(|e| format!("{title}: {e}"))
    }

    fn read_line(&mut self, old: &Arg, new: &Arg, options: &Arg, what: &str) -> Done<Line> {
        let units = KindId::of(UNITS).expect("units are a kind");
        let (old, new) = (self.named(units, old, what)?, self.named(units, new, what)?);
        let Arg::Table(options) = options else { return Err(format!("{what}: its options are a table")) };
        let (mut epoch, mut costs) = (None, None);
        for (key, value) in options {
            match (key, value) {
                (Key::Name(name), _) if name == "epoch" => {
                    self.epoch_number(value).ok_or_else(|| format!("{what}: {EPOCH_GIVEN}"))?;
                    epoch = if let Arg::Row(row) = value { Some(row.serial) } else { None };
                }
                (Key::Name(name), Arg::Table(entries)) if name == "cost" => {
                    let mut given = [0; COSTS.len()];
                    for (key, value) in entries {
                        let at = COSTS.iter().position(|(name, _)| *key == Key::Name(name.to_string()));
                        match (at, value) {
                            (Some(at), Arg::Number(n)) if n.trunc() == *n && (0.0..=1e9).contains(n) => {
                                given[at] = *n as i64;
                            }
                            _ => return Err(format!("{what}: a cost is food, wood, stone, gold or iron = a number")),
                        }
                    }
                    costs = Some(given);
                }
                (Key::Name(name), _) if name == "cost" => {
                    return Err(format!("{what}: cost is a table, {{ food = 115, gold = 115 }}"));
                }
                (Key::Name(name), _) => return Err(format!("{what}: no option {name} (epoch, cost)")),
                _ => return Err(format!("{what}: no option without a name (epoch, cost)")),
            }
        }
        Ok(Line { old, new, epoch: epoch.ok_or_else(|| format!("{what}: the upgrade's epoch is given"))?, costs })
    }

    fn make_line(&mut self, line: &Line, title: &str, log: &mut Vec<String>) -> Done<RowRef> {
        if line.old == line.new {
            return Err("the old unit and the new one are the same unit".to_string());
        }
        for name in [TECH_TREE, UNITS, BUTTONS, EFFECTS, EVENTS] {
            self.db.open(name)?;
        }
        let units = &self.db.tables[UNITS];
        let class = |unit: usize| units.number(unit, "mUnitType");
        let trained_by = |unit: usize| units.number(unit, "mTechnology");
        let (old_class, new_class) = (class(line.old), class(line.new));
        let (old_name, new_name) = (units.row_name(line.old), units.row_name(line.new));

        // ---- what the line is made from: every refusal comes before any row is made
        let tree = &self.db.tables[TECH_TREE];
        let old_tech = technology(tree, trained_by(line.old))
            .ok_or_else(|| format!("the old unit, {old_name}, has no technology that trains it"))?;
        let new_tech = technology(tree, trained_by(line.new)).filter(|t| *t != old_tech);
        let chain = Database::chain(tree)?;
        let place = |tech: usize| {
            let number = tree.number(tree.group_head(tech), "mID");
            chain.iter().position(|e| *e == number)
        };
        let epoch = tree.find_serial(line.epoch).ok_or("the epoch was removed")?;
        if place(epoch) < place(old_tech) {
            return Err(format!("the upgrade's epoch comes before {old_name}'s own"));
        }
        // the upgrade into the old unit: the new one needs it, and has its cost and time. Without one, the time is that
        // of the latest unit upgrade, up to the line's epoch, of the building that trains the old unit.
        let into = self.upgrade(old_class, "mNewUnitClass");
        let buildings: Vec<u32> = tree.rows[old_tech].list.clone();
        let like = into.or_else(|| {
            let of_building = |t: usize| buildings.first().is_some_and(|b| tree.rows[t].list.contains(b));
            let upgrades = technologies(tree).filter(|&t| {
                tree.number(t, "mKind") == RESEARCH
                    && !self.conversions(t).is_empty()
                    && of_building(t)
                    && place(t) <= place(epoch)
            });
            // (the first of the latest epoch's)
            upgrades.fold(None, |best, t| match best {
                Some(b) if place(t) <= place(b) => best,
                _ => Some(t),
            })
        });
        let costs = match (line.costs, into) {
            (Some(costs), _) => costs,
            (None, Some(into)) => COSTS.map(|(_, field)| tree.number(into, field)),
            (None, None) => {
                return Err(format!(
                    "no upgrade turns another unit into {old_name} to take the cost from: give cost = {{ ... }}"
                ))
            }
        };
        let parents: Vec<usize> = (0..units.rows.len()).filter(|&u| buildings.contains(&(class(u) as u32))).collect();
        let room = units.find_name("mAttributes").map(|(at, _)| at).ok_or("a unit has no list of technologies")?;
        for &building in &parents {
            if units.number(building, "mNumAttributes") + ADDED > units.count(building, room) as i64 {
                return Err(format!("the list of {} has no room for the line", units.row_name(building)));
            }
        }
        let replaced = self.upgrade(old_class, "mUnitClass");

        let field = |t: usize, name: &str| tree.number(t, name);
        let buttons = &self.db.tables[BUTTONS];
        let old_button = field(old_tech, "mButton");
        let on_panel = |name: &str| {
            usize::try_from(old_button).ok().filter(|b| *b < buttons.rows.len()).map_or(-1, |b| buttons.number(b, name))
        };
        let (old_slot, button_key) = (on_panel("mPosition"), on_panel("mHotKey"));
        let old_id = field(old_tech, "mID");
        let old_key = field(old_tech, "mHotKey");
        let build_time = like.map(|t| field(t, "mBuildTime"));
        let like_button = like.map_or(old_button, |t| field(t, "mButton"));
        let into_id = into.map(|t| (field(t, "mID"), field(t, "mButton")));
        let old_serial = tree.rows[old_tech].serial;
        let new_serial = new_tech.map(|t| tree.rows[t].serial);

        // ---- a line out of the old unit there already: the later one wins, the earlier is hidden
        if let Some(earlier) = replaced {
            let tree = self.table_mut(TECH_TREE);
            tree.set_number(earlier, "mObsoletedByDefault", 1);
            let name = tree.row_name(earlier);
            log.push(format!("{title}: it takes the place of the upgrade \"{name}\""));
        }

        // ---- the new unit's technology: its own, shown, else a copy of the old unit's
        let new = match new_serial {
            Some(serial) => serial,
            None => {
                let new = self.copy_technology(old_serial, line.epoch, &new_name)?;
                self.set_technology(new, &[("mUnitClass", new_class)]);
                let id = self.technology_number(new, "mID");
                self.table_mut(UNITS).set_number(line.new, "mTechnology", id);
                new
            }
        };
        let own_button = self.technology_number(new, "mButton");
        let is_button = own_button > 0 && own_button < self.db.tables[BUTTONS].rows.len() as i64;
        let from = if is_button { own_button } else { old_button };
        let button = self.add_button(from, Place { slot: old_slot, key: button_key }, &new_name)?;
        self.set_technology(new, &[("mObsoletedByDefault", 0), ("mHotKey", old_key), ("mButton", button)]);
        let new_id = self.technology_number(new, "mID");

        // ---- the upgrade: a research of the old unit's buildings, in the line's epoch
        let upgrade_name = format!("{new_name} Upgrade");
        let upgrade = self.copy_technology(old_serial, line.epoch, &upgrade_name)?;
        let name_id = self.table_mut(UNITS).number(line.new, "mNameStringID");
        let name_id = self.strings.upgrade_name(name_id, new_class).ok_or("no number is left for a new string")?;
        // its button: the one of the upgrade into the old unit, else a copy of a unit upgrade's in the slot above
        let button = match into_id {
            Some((_, button)) => button,
            None => self.add_button(like_button, Place { slot: old_slot + SLOTS_PER_ROW, key: -1 }, &upgrade_name)?,
        };
        self.set_technology(
            upgrade,
            &[
                ("mKind", RESEARCH),
                ("mMakesUnit", 0),
                ("mUnitClass", 0),
                ("mHotKey", -1),
                ("mObsoleteEvent", 0),
                ("mObsoletedByDefault", 0),
                ("mCountsTowardEpoch", 0),
                ("mNameID", name_id),
                ("mButton", button),
            ],
        );
        self.set_technology(upgrade, &std::array::from_fn::<_, 5, _>(|i| (COSTS[i].1, costs[i])));
        if let Some(time) = build_time {
            self.set_technology(upgrade, &[("mBuildTime", time)]);
        }
        self.set_needs(upgrade, into_id.map(|(id, _)| id));
        let upgrade_id = self.technology_number(upgrade, "mID");

        // ---- what its research does
        let effects = [
            self.add_effect(new_id, Change::Prerequisite),
            self.add_effect(old_id, Change::Obsolete),
            self.add_effect(new_id, Change::Units { from: old_class, to: new_class }),
        ];
        let events = self.table_mut(EVENTS);
        let event = events.add_row(0);
        set_text(events, event, &format!("{upgrade_name} Researched"))?;
        let (list, _) = events.find_name("effects").ok_or("an event has no effects")?;
        events.set_list(event, list, &effects.map(|e| e as f64))?;
        self.set_technology(upgrade, &[("mResearchedEvent", event as i64)]);
        self.set_needs(new, Some(upgrade_id));

        // ---- both on the panels of the buildings that train the old unit
        let units = self.table_mut(UNITS);
        for building in parents {
            for id in [upgrade_id, new_id] {
                let count = units.number(building, "mNumAttributes");
                let mut listed = (0..count as usize).map(|k| units.get(building, room, k));
                if !listed.any(|v| v == Ok(Value::Number(id as f64))) {
                    units.set(building, room, count as usize, &Value::Number(id as f64))?;
                    units.set_number(building, "mNumAttributes", count + 1);
                }
            }
        }
        log.push(format!("{title}: \"{upgrade_name}\" is the technology {upgrade_id}"));
        Ok(RowRef { kind: KindId::of(TECH_TREE).expect("technologies are a kind"), serial: upgrade })
    }

    fn table_mut(&mut self, name: &str) -> &mut ModTable {
        self.db.tables.get_mut(name).expect("the line's tables are read")
    }

    /// The effects of the technology's researched event that turn units into others.
    fn conversions(&self, tech: usize) -> Vec<usize> {
        let (tree, events, effects) = (&self.db.tables[TECH_TREE], &self.db.tables[EVENTS], &self.db.tables[EFFECTS]);
        let event = usize::try_from(tree.number(tech, "mResearchedEvent")).ok().filter(|e| *e > 0);
        let listed = event.and_then(|e| events.rows.get(e)).map_or(&[][..], |e| &e.list);
        let rows = listed.iter().map(|e| *e as usize).filter(|e| (1..effects.rows.len()).contains(e));
        rows.filter(|&e| effects.number(e, "mKind") == CONVERT_UNITS).collect()
    }

    /// The first upgrade, not hidden, out of a unit type (`mUnitClass`) or into it (`mNewUnitClass`).
    fn upgrade(&self, class: i64, field: &str) -> Option<usize> {
        let (tree, effects) = (&self.db.tables[TECH_TREE], &self.db.tables[EFFECTS]);
        let shown = technologies(tree).filter(|&t| tree.number(t, "mObsoletedByDefault") == 0);
        let turns = |t: &usize| self.conversions(*t).iter().any(|&e| effects.number(e, field) == class);
        shown.filter(turns).min()
    }

    fn technology_number(&self, tech: Serial, field: &str) -> i64 {
        let tree = &self.db.tables[TECH_TREE];
        tree.find_serial(tech).map_or(0, |row| tree.number(row, field))
    }

    fn set_technology(&mut self, tech: Serial, fields: &[(&str, i64)]) {
        let tree = self.table_mut(TECH_TREE);
        if let Some(row) = tree.find_serial(tech) {
            fields.iter().for_each(|(name, value)| tree.set_number(row, name, *value));
        }
    }

    /// The one technology a technology needs, or none.
    fn set_needs(&mut self, tech: Serial, id: Option<i64>) {
        let ids = std::iter::once(id.unwrap_or(0)).chain(std::iter::repeat(0));
        let fields: Vec<_> = PREREQUISITES.iter().copied().zip(ids).collect();
        self.set_technology(tech, &fields);
    }

    /// A copy of a technology under an epoch, with its own id and name.
    fn copy_technology(&mut self, from: Serial, epoch: Serial, name: &str) -> Done<Serial> {
        let tree = self.table_mut(TECH_TREE);
        let from = tree.find_serial(from).ok_or("the technology was removed")?;
        let (made, head) = (tree.add_row(from), tree.find_serial(epoch).ok_or("the epoch was removed")?);
        let serial = tree.rows[made].serial;
        if tree.group_head(made) != head {
            // (moved, not `move_to_group`: that leaves an empty row where a listed one was)
            let row = tree.rows.remove(made);
            let end = tree.group_end(tree.find_serial(epoch).ok_or("the epoch was removed")?);
            tree.rows.insert(end, row);
        }
        let (row, head) = (tree.find_serial(serial).expect("just made"), tree.find_serial(epoch).expect("there"));
        let (id, number) = (tree.free_technology_id(head), tree.number(head, "mID"));
        tree.set_number(row, "mID", id);
        tree.set_number(row, "mEpoch", number);
        tree.rows[row].no_epoch = Some(false);
        set_text(tree, row, name)?;
        Ok(serial)
    }

    fn add_effect(&mut self, technology: i64, change: Change) -> usize {
        let (kind, from, to) = match change {
            Change::Prerequisite => (SET_PREREQUISITE, -1, -1),
            Change::Obsolete => (MAKE_OBSOLETE, -1, -1),
            Change::Units { from, to } => (CONVERT_UNITS, from, to),
        };
        let effects = self.table_mut(EFFECTS);
        let row = effects.add_row(0);
        for field in ["mValue", "mOffset", "mFactor", "mAreaEffect", "mTerrainType"] {
            effects.set_number(row, field, 0);
        }
        for field in ["mUnitSet", "mMediaIndex", "mAttribute", "mSoundID"] {
            effects.set_number(row, field, -1);
        }
        let given = [("mKind", kind), ("mTechnology", technology), ("mUnitClass", from), ("mNewUnitClass", to)];
        given.iter().for_each(|(field, value)| effects.set_number(row, field, *value));
        row
    }

    pub fn add_button(&mut self, from: i64, place: Place, name: &str) -> Done<i64> {
        let buttons = self.table_mut(BUTTONS);
        let from = usize::try_from(from).ok().filter(|b| *b < buttons.rows.len()).ok_or("it has no button")?;
        let row = buttons.add_row(from);
        set_text(buttons, row, name)?;
        buttons.set_number(row, "mPosition", place.slot);
        buttons.set_number(row, "mHotKey", place.key);
        Ok(row as i64)
    }
}

/// Where a button is on the panel, and its hot key (-1: none).
pub struct Place {
    pub slot: i64,
    pub key: i64,
}

/// What an upgrade's event does with a technology.
enum Change {
    Prerequisite,
    Obsolete,
    Units { from: i64, to: i64 },
}

fn technologies(tree: &ModTable) -> impl Iterator<Item = usize> + '_ {
    (0..tree.rows.len()).filter(|&i| !tree.rows[i].is_epoch)
}

/// The technology of an id: no epoch.
pub fn technology(tree: &ModTable, id: i64) -> Option<usize> {
    let row = technologies(tree).find(|&i| id > 0 && tree.number(i, "mID") == id);
    row.filter(|_| epoch_row(tree, id).is_none())
}

fn set_text(t: &mut ModTable, row: usize, name: &str) -> Done<()> {
    let field = t.name_field().ok_or("a row has no name")?;
    let (at, _) = t.find_name(field.name).ok_or("a row has no name")?;
    t.set(row, at, 0, &Value::Text(name.as_bytes().to_vec()))
}
