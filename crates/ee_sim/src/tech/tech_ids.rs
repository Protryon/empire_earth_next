//! The loaded tech store owns the epoch count, names, and node-to-epoch
//! mapping as one catalog. Loading another file replaces the lookup tables
//! before publishing its final block count.

use super::nodes::{fill_from_record, EeTechTreeRecord};
use super::store;
use super::tree::{class_cost_factor, class_costs};
use crate::ids::ClassId;
use crate::ids::TechnologyId;
use crate::ids::{ButtonHandle, TechNodeId, TechTreeId};
use ee_base::string_ids::{IDS_EPOCH_NAME_FIRST, IDS_RANDOM_EPOCH};
use ee_data::era::{Era, Eras};
use ee_data::saved_rows::Rows;
use std::collections::BTreeMap;
use std::sync::Arc;

/// The original's epoch count (`kTechEpochAll`).
pub const EE_TECH_DEFAULT_EPOCH_COUNT: i32 = 15;

#[derive(Debug)]
pub(super) struct EpochCatalog {
    pub(super) count: i32,
    node_epochs: BTreeMap<TechnologyId, i32>,
    titles: Arc<Vec<i32>>,
    eras: Eras,
    rows: Arc<Rows>,
}

impl Default for EpochCatalog {
    fn default() -> Self {
        Self {
            count: EE_TECH_DEFAULT_EPOCH_COUNT,
            node_epochs: BTreeMap::new(),
            titles: Arc::default(),
            eras: Eras::default(),
            rows: Arc::default(),
        }
    }
}

impl EpochCatalog {
    pub(super) fn epoch_of(&self, id: TechnologyId) -> i32 {
        if super::tree::is_epoch_id(id, self.count) {
            return id.raw();
        }
        self.node_epochs.get(&id).copied().unwrap_or(-1)
    }

    fn title_id(&self, epoch: i32) -> i32 {
        self.labels().title_id(epoch)
    }

    fn labels(&self) -> EpochTitles {
        EpochTitles {
            count: self.count,
            titles: self.titles.clone(),
            first: IDS_EPOCH_NAME_FIRST as i32,
            random: IDS_RANDOM_EPOCH as i32,
        }
    }
}

/// An immutable list of display strings from one database revision. A reload
/// replaces its table without invalidating an in-progress form or load message.
#[derive(Debug, Clone)]
pub struct EpochTitles {
    pub count: i32,
    titles: Arc<Vec<i32>>,
    first: i32,
    random: i32,
}

impl EpochTitles {
    /// A contiguous string table with the random label at the end. Out-of-range
    /// saved selections still use the table's own base when looking up labels.
    pub fn sequential(count: i32, first: i32) -> Self {
        Self { count, titles: Arc::default(), first, random: first.wrapping_add(count) }
    }

    /// Localized title IDs followed by the separate random choice.
    pub fn from_ids(titles: Vec<i32>, random: i32) -> Self {
        Self { count: titles.len() as i32, titles: Arc::new(titles), first: IDS_EPOCH_NAME_FIRST as i32, random }
    }

    pub fn title_id(&self, epoch: i32) -> i32 {
        if super::tree::is_epoch_id(TechnologyId::of_epoch(epoch), self.count) {
            if let Some(&title) = self.titles.get(epoch as usize).filter(|&&title| title != 0) {
                return title;
            }
        }
        if epoch == self.count {
            return self.random;
        }
        self.first.wrapping_add(epoch)
    }
}

/// One complete file record, read before borrowing the world to publish it.
pub struct DatabaseEntry {
    pub record: EeTechTreeRecord,
    pub classes: Vec<ClassId>,
    pub button: Option<ButtonHandle>,
}

impl store::TechStore {
    pub fn epoch_titles(&self) -> EpochTitles {
        self.epochs.labels()
    }

    /// Count from this database, which can differ from an individual tree's list length.
    pub fn epoch_count(&self) -> i32 {
        self.epochs.count
    }

    /// The era of an epoch's place (`None`: no such epoch): what a rule about an epoch asks.
    pub fn era(&self, epoch: i32) -> Option<Era> {
        self.epochs.eras.at(epoch)
    }

    /// The era as the computer players' scripts have it (lib/era.lua). What is no epoch, such as the random choice of
    /// the game options, keeps its number.
    pub fn era_number(&self, epoch: i32) -> i32 {
        self.era(epoch).map_or(epoch, |era| era as i32)
    }

    /// The eras of the loaded epochs, by their ids.
    pub fn set_eras(&mut self, eras: Eras) {
        self.epochs.eras = eras;
    }

    /// The rows of the loaded tables, for the files that hold their numbers.
    pub fn rows(&self) -> &Arc<Rows> {
        &self.epochs.rows
    }

    pub fn set_rows(&mut self, rows: Rows) {
        self.epochs.rows = Arc::new(rows);
    }

    /// `EEIsEpochID` in this database: an epoch's id is its position.
    pub fn is_epoch_id(&self, id: TechnologyId) -> bool {
        super::tree::is_epoch_id(id, self.epochs.count)
    }

    /// `EETechTreeEpochOf` in this database: an epoch's own id, else the block the node was loaded in, else -1.
    pub fn epoch_of(&self, id: TechnologyId) -> i32 {
        self.epochs.epoch_of(id)
    }

    /// Loaded title string, default epoch name, or the game options' random epoch in this database.
    pub fn epoch_title_id(&self, epoch: i32) -> i32 {
        self.epochs.title_id(epoch)
    }

    /// Keep the previous epoch count until the entire file has been read.
    pub fn begin_database(&mut self) {
        self.epochs.node_epochs.clear();
        self.epochs.titles = Arc::default();
    }

    /// The tree was made with the epochs of the game's own tables: those past the file's go.
    pub fn finish_database(&mut self, tree: TechTreeId, count: i32) {
        self.epochs.count = count;
        while self.tree_fields(tree).epochs().len() > count.max(0) as usize {
            let epoch = self.tree_fields_mut(tree).epochs_mut().pop().expect("an epoch past the file's");
            self.remove_node(epoch);
        }
        let t = self.tree_fields_mut(tree);
        t.start_epoch = 0;
        t.is_loaded = false;
        t.end_epoch = count.wrapping_sub(1);
    }

    /// Allocate before the first file operation on the block, like Epoch::Load.
    pub fn prepare_epoch(&mut self, tree: TechTreeId, index: usize) -> TechNodeId {
        self.grow_epochs(tree, index + 1);
        let epoch = self.tree_fields(tree).epochs()[index];
        let data = self.new_data();
        let fields = self.fields_mut(epoch);
        fields.data = Some(data);
        fields.tree = Some(tree);
        epoch
    }

    pub fn prepare_node(&mut self, epoch: TechNodeId) -> TechNodeId {
        let node = self.new_node(false);
        let data = self.new_data();
        let tree = self.fields(epoch).tree;
        let fields = self.fields_mut(node);
        fields.data = Some(data);
        fields.tree = tree;
        node
    }

    pub fn load_database_epoch(&mut self, epoch: TechNodeId, entry: DatabaseEntry) {
        let DatabaseEntry { record, classes, button } = entry;
        let (n, d) = self.node_and_data_mut(epoch).expect("allocated epoch data");
        d.classes.classes = classes;
        fill_from_record(n, &mut d.fields, &record, true);
        n.button = button;
        self.epochs.set_title(record.id, record.title_id);
    }

    pub fn load_database_node(&mut self, node: TechNodeId, entry: DatabaseEntry) {
        let DatabaseEntry { record, classes, button } = entry;
        let initial_epoch = self.epochs.epoch_of(TechnologyId::new(record.id));
        let (n, d) = self.node_and_data_mut(node).expect("allocated node data");
        d.classes.classes = classes;
        fill_from_record(n, &mut d.fields, &record, false);
        let factors = [record.factor1, record.factor2, record.factor3, record.factor4];
        let costs = &mut d.classes.costs;
        for (k, &class) in d.classes.classes.iter().enumerate() {
            if !costs.iter().any(|&(key, _)| key == class) {
                let table = class_costs(&d.fields.costs, class_cost_factor(k as u32, &factors));
                costs.push((class, table));
            }
        }
        n.epoch = initial_epoch;
        n.button = button;
    }

    /// The containing file block determines the epoch. Like std::map::insert,
    /// a repeated id leaves the first node in the epoch's ordered list.
    pub fn index_database_node(&mut self, epoch: TechNodeId, epoch_id: i32, node: TechNodeId) {
        let id = self.node_data(node).expect("loaded node").fields.id;
        self.fields_mut(node).epoch = epoch_id;
        self.register_node_epoch(id, epoch_id);
        self.lists_mut(epoch).expect("epoch lists").nodes.entry(id).or_insert(node);
    }

    pub(crate) fn register_node_epoch(&mut self, id: TechnologyId, epoch: i32) {
        self.epochs.node_epochs.insert(id, epoch);
    }
}

impl EpochCatalog {
    fn set_title(&mut self, epoch: i32, title: i32) {
        if epoch < 0 {
            return;
        }
        let titles = Arc::make_mut(&mut self.titles);
        if titles.len() <= epoch as usize {
            titles.resize(epoch as usize + 1, 0);
        }
        titles[epoch as usize] = title;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_world_keeps_its_database_across_game_resets() {
        let mut first = crate::World::new();
        let other = crate::World::new();
        first.tech_mut().epochs.count = 16;
        first.tech_mut().epochs.node_epochs.insert(TechnologyId::new(5000), 15);
        first.clear();
        assert_eq!(first.tech().epoch_count(), 16);
        assert_eq!(other.tech().epoch_count(), EE_TECH_DEFAULT_EPOCH_COUNT);
        assert_eq!(first.tech().epochs.epoch_of(TechnologyId::new(15)), 15);
        assert_eq!(first.tech().epochs.epoch_of(TechnologyId::new(5000)), 15);
        assert_eq!(first.tech().epochs.title_id(16), IDS_RANDOM_EPOCH as i32);
        assert_eq!(other.tech().epochs.epoch_of(TechnologyId::new(15)), -1);
        assert_eq!(other.tech().epochs.epoch_of(TechnologyId::new(5000)), -1);
        assert_eq!(other.tech().epochs.title_id(15), IDS_RANDOM_EPOCH as i32);
    }

    #[test]
    fn database_blocks_own_node_ids_and_keep_the_first_class_cost() {
        let mut s = store::TechStore::default();
        let tree = s.global_tree();
        s.begin_database();
        let epoch = s.prepare_epoch(tree, 3);
        s.load_database_epoch(
            epoch,
            DatabaseEntry {
                record: EeTechTreeRecord { id: 3, title_id: 40003, ..Default::default() },
                classes: vec![],
                button: None,
            },
        );
        assert_eq!(s.epochs.count, EE_TECH_DEFAULT_EPOCH_COUNT);
        let mut add = || {
            let node = s.prepare_node(epoch);
            s.load_database_node(
                node,
                DatabaseEntry {
                    record: EeTechTreeRecord { id: 1074, cost3: 15, factor1: 0.5, ..Default::default() },
                    classes: [40, 41, 40].map(ClassId::new).to_vec(),
                    button: None,
                },
            );
            s.index_database_node(epoch, 3, node);
            node
        };
        let first = add();
        let duplicate = add();
        assert_ne!(first, duplicate);
        // a tree made with more epochs than the file has
        s.grow_epochs(tree, 6);
        assert_eq!(s.tree_fields(tree).epochs().len(), 6);
        s.finish_database(tree, 4);
        assert_eq!((s.tree_fields(tree).end_epoch, s.tree_fields(tree).epochs().len()), (3, 4));
        assert_eq!(s.epochs.title_id(3), 40003);
        assert_eq!(s.tree_get(tree, TechnologyId::new(1074)), Some(first));
        assert_eq!(s.fields(first).epoch, 3);
        let costs = &s.node_data(first).unwrap().classes.costs;
        assert_eq!(costs.len(), 2);
        assert_eq!((costs[0].0, costs[0].1[3]), (ClassId::new(40), 15));
        assert_eq!((costs[1].0, costs[1].1[3]), (ClassId::new(41), 7));
    }

    #[test]
    fn displayed_titles_keep_their_count_and_strings_across_database_reloads() {
        let mut store = store::TechStore::default();
        store.epochs.count = 3;
        store.epochs.set_title(1, 45001);
        let displayed = store.epochs.labels();
        store.epochs.set_title(1, 46001);
        assert_eq!(displayed.title_id(1), 45001);
        assert_eq!(store.epoch_title_id(1), 46001);
        store.begin_database();
        store.epochs.count = 4;
        assert_eq!(displayed.count, 3);
        assert_eq!(displayed.title_id(1), 45001);
        assert_eq!(displayed.title_id(3), IDS_RANDOM_EPOCH as i32);
        assert_eq!(store.epoch_title_id(3), IDS_EPOCH_NAME_FIRST as i32 + 3);
    }

    #[test]
    fn a_negative_epoch_uses_the_catalogs_fallback_base() {
        let titles = EpochTitles::sequential(6, 600);
        assert_eq!(titles.title_id(-2), 598);
        assert_eq!(titles.title_id(6), 606);
        assert_eq!(titles.title_id(7), 607);
        assert_eq!(store::TechStore::default().epoch_title_id(-2), 30143);
    }

    #[test]
    fn epochs_and_nodes() {
        let mut s = store::TechStore::default();
        assert_eq!(s.epoch_count(), EE_TECH_DEFAULT_EPOCH_COUNT);
        assert!(
            s.is_epoch_id(TechnologyId::new(0))
                && s.is_epoch_id(TechnologyId::new(14))
                && !s.is_epoch_id(TechnologyId::new(15))
                && !s.is_epoch_id(TechnologyId::new(-1))
        );
        assert_eq!(s.epoch_of(TechnologyId::new(3)), 3);
        assert_eq!(s.epoch_of(TechnologyId::new(1074)), -1);
        s.register_node_epoch(TechnologyId::new(1074), 0);
        s.register_node_epoch(TechnologyId::new(5080), 4);
        assert_eq!(s.epoch_of(TechnologyId::new(1074)), 0);
        assert_eq!(s.epoch_of(TechnologyId::new(5080)), 4);
        assert_eq!(s.epoch_title_id(3), 30148);
        s.epochs.set_title(3, 40003);
        assert_eq!(s.epoch_title_id(3), 40003);
        assert_eq!(s.epoch_title_id(15), 30160);
        assert_eq!(s.epoch_title_id(16), 30161);
        s.epochs.count = 16;
        assert!(s.is_epoch_id(TechnologyId::new(15)));
        s.begin_database();
        assert_eq!(s.epoch_of(TechnologyId::new(5080)), -1);
        assert_eq!(s.epoch_title_id(3), 30148);
    }
}
