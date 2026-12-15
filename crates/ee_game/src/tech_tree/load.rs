//! Read database epochs, node data and unit-class costs. Player tree ownership
//! and save streams are handled by ee_sim::tech.
#![allow(clippy::not_unsafe_ptr_arg_deref, clippy::missing_safety_doc)]

use std::cell::Cell;
use std::ffi::c_void;

use ee_sim::ids::TechNodeId;
use ee_sim::tech::ffi::ee_tech_needs_unit_media;
use ee_sim::tech::nodes::{fill_from_record, EeTechNodeDataFields, EeTechNodeFields, EeTechTreeRecord};
use ee_sim::tech::nodes_capture::ee_tech_capture_node_walk;
use ee_sim::tech::store;
use ee_sim::tech::tech_ids::{ee_tech_epoch_of, ee_tech_register_node, ee_tech_set_epoch_title};
use ee_sim::tech::tree::{class_cost_factor, class_costs};

use super::host::{ee_gamecpp_tech_sum_costs, epoch_insert};
use super::objects as ob;
use crate::gamecpp::persistent::Pf;
use crate::gamecpp::P;

/// `kErrorOK`.
const TB_OK: i64 = 0;
/// `kTechFirstNodeID` (static_assert'd in EETechTreeEpoch.cpp): the first id of a node (an epoch's ids are below).
const TB_FIRST_NODE_ID: i32 = 1000;

/// The tree's player index (`mPlayerIndex`).
pub(crate) fn player_index(tree: P) -> i32 {
    ob::with_tree(tree, |t| t.mPlayerIndex)
}

/// The tree's player pointer (`mPlayer`; 0 when none is set).
pub(crate) fn player_pointer(tree: P) -> P {
    ob::with_tree(tree, |t| t.mPlayer.raw() as P)
}

pub(crate) fn data_of(node: TechNodeId) -> EeTechNodeDataFields {
    ob::nd(node)
}

pub(crate) fn node_record(node: TechNodeId) -> EeTechNodeFields {
    ob::nf(node)
}

/// The node's unit classes (its data's; none without data).
fn unit_classes(node: TechNodeId) -> Vec<u32> {
    store::with(|s, _| s.node_data(node).map_or_else(Vec::new, |d| d.unit_classes().to_vec()))
}

/// The record and the unit classes of a node or an epoch, after `mData` is made: the record read, the unit class
/// count (its status the result) and each class read, the record's fields filled in.
fn read_record(node: TechNodeId, file: P, epoch: bool) -> (EeTechTreeRecord, i64) {
    let mut bytes = [0; std::mem::size_of::<EeTechTreeRecord>()];
    let f = Pf(file);
    f.read_chars(&mut bytes);
    let record = EeTechTreeRecord::from_db_bytes(&bytes);
    let mut count: u32 = 0;
    let result = f.read_ulong(&mut count);
    // each class read in place (its read's result ignored, as the original's)
    let mut classes: Vec<u32> = vec![0; count as usize];
    for class in classes.iter_mut() {
        f.read_ulong(class);
    }
    store::with_mut(|s| {
        let (n, d) = s.node_and_data_mut(node).expect("the node's new data");
        d.classes.classes = classes;
        fill_from_record(n, &mut d.fields, &record, epoch);
    });
    (record, result)
}

/// EETechTreeNode::Load: the node's record from the tech tree file, a cost table per unit class scaled by its
/// factor, its epoch and its button.
pub fn ee_gamecpp_tech_node_load(node: TechNodeId, file: *mut c_void, tree: *mut c_void) -> i32 {
    let file = file as P;
    ob::data_new(node);
    ob::set_tree(node, tree as P);
    let (record, result) = read_record(node, file, false);
    let data = data_of(node);
    let classes = unit_classes(node);
    for (k, &class) in classes.iter().enumerate() {
        // the k-th class's table: every cost times the record's factor of that class (ee_tech class_costs)
        let base: [i32; 7] = std::array::from_fn(|r| data.mCosts[r]);
        let factors = [record.mFactor1, record.mFactor2, record.mFactor3, record.mFactor4];
        let table = class_costs(&base, class_cost_factor(k as u32, &factors));
        // the map's insert: keyed by the class as a long, a key already there kept
        ob::update_data(node, |d| {
            let costs = &mut d.classes.costs;
            if !costs.iter().any(|&(key, _)| key == class as i32) {
                costs.push((class as i32, table));
            }
        });
    }
    // a node's epoch: set by its epoch's Load (the block holding it)
    let epoch = ee_tech_epoch_of(data.mID as i32) as i32;
    ob::update(node, |n| n.mEpoch = epoch);
    ob::set_button_id(node, record.mButton as i32);
    result as i32
}

/// EETechTreeEpoch::Load: the epoch's record and its tech nodes from the tech tree file (nodes with epoch ids are
/// dropped).
pub fn ee_gamecpp_tech_epoch_load(epoch: TechNodeId, file: *mut c_void, tree: *mut c_void) -> i32 {
    let file = file as P;
    let tree = tree as P;
    ob::set_tree(epoch, tree);
    ob::data_new(epoch);
    let mut node_count: u32 = 0;
    Pf(file).read_ulong(&mut node_count);
    let (record, mut result) = read_record(epoch, file, true);
    let data = data_of(epoch);
    if tree == ob::global_tree() {
        // the epochs' titles (EEEpochTitleID: ee_sim tech tech_ids.rs)
        ee_tech_set_epoch_title(data.mID as i32, node_record(epoch).mTitleID as i32);
    }
    ob::set_button_id(epoch, record.mButton as i32);
    if result == TB_OK {
        for _ in 0..node_count {
            if result != TB_OK {
                break;
            }
            let node = ob::node_new();
            result = ee_gamecpp_tech_node_load(node, file as *mut c_void, ob::tree_of(epoch) as *mut c_void) as i64;
            let id = data_of(node).mID;
            if result == TB_OK && id >= TB_FIRST_NODE_ID {
                // the node belongs to the epoch whose block holds it (the original: id / 1000 - 1)
                ob::update(node, |n| n.mEpoch = data.mID);
                ee_tech_register_node(id as i32, data.mID as i32);
                epoch_insert(epoch, node);
            } else {
                ee_gamecpp_tech_node_unload(node);
                ee_sim::tech::tree_objects::delete_node(node);
            }
        }
    }
    result as i32
}

/// EETechTreeNode::Unload: the node's data deleted; 0.
pub fn ee_gamecpp_tech_node_unload(node: TechNodeId) -> i32 {
    ob::data_delete(node);
    0
}

/// EETechTreeNode::NeedsUnitMedia (`captured`: TNMT records the answer) and NeedsUnitMediaUncaptured: whether the
/// node makes a building or mine whose media this game needs (ee_tech tree.rs needs_unit_media).
pub fn ee_gamecpp_tech_needs_unit_media(n: TechNodeId, captured: bool) -> bool {
    // the node's class (none for an id 0 or less or an empty table entry) and its family
    let unit_class = data_of(n).mUnitClass;
    let family = if unit_class > 0 {
        crate::gamecpp::records::with_class_at(unit_class as usize, |class| class.family() as i32)
    } else {
        None
    };
    let f = node_record(n);
    let tree = ob::tree_of(n);
    let start = ob::with_tree(tree, |t| t.mStartEpoch);
    let result = ee_tech_needs_unit_media(
        family.is_some(),
        family.unwrap_or(-1),
        f.mScenEditorObsoleted,
        f.mObsoleteEpoch as i32,
        start as i32,
    );
    if captured {
        let nf = ob::nf(n);
        let nd = store::data_fields(n);
        ee_tech_capture_node_walk(
            10,
            Some(&nf),
            nd.as_ref(),
            ob::tree_id(tree),
            unit_class,
            family.unwrap_or(-1),
            result as i32,
        );
    }
    result
}

#[derive(Default)]
pub(crate) struct TbRecord(pub(crate) Vec<u8>);

impl TbRecord {
    pub(crate) fn i32(&mut self, v: i32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    pub(crate) fn u32(&mut self, v: u32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    pub(crate) fn bytes(&mut self, v: &[u8]) {
        self.0.extend_from_slice(v);
    }
    pub(crate) fn commit(self, tag: &[u8; 4]) {
        ee_sim::app::capture::commit(u32::from_le_bytes(*tag), &self.0);
    }
}

thread_local! {
    /// SumCosts' depth: only the outermost call is recorded (the walk's own recursion is not a call of the game's).
    static TB_SUM_DEPTH: Cell<i32> = const { Cell::new(0) };
}

/// EETechTree::SumCosts: the resource costs of a tech and every unresearched prerequisite and upgrade path to it;
/// TSUM (TEST ONLY) records the outermost call: player, id, unit class, the seven costs before and after.
pub fn ee_gamecpp_tech_sum_costs_captured(tree: *mut c_void, id: i32, unit_class: i32, costs: &mut [i32; 7]) {
    if ee_sim::app::capture::ee_app_capture_active() && TB_SUM_DEPTH.get() == 0 {
        TB_SUM_DEPTH.set(TB_SUM_DEPTH.get() + 1);
        let mut r = TbRecord::default();
        r.i32(player_index(tree as P));
        r.i32(id);
        r.i32(unit_class);
        for &c in costs.iter() {
            r.i32(c);
        }
        ee_gamecpp_tech_sum_costs(tree, id, unit_class, costs);
        for &c in costs.iter() {
            r.i32(c);
        }
        r.commit(b"TSUM");
        TB_SUM_DEPTH.set(TB_SUM_DEPTH.get() - 1);
        return;
    }
    ee_gamecpp_tech_sum_costs(tree, id, unit_class, costs);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_record_appends_little_endian() {
        let mut r = TbRecord::default();
        r.i32(-1);
        r.u32(2);
        r.bytes(&[7]);
        assert_eq!(r.0, vec![0xff, 0xff, 0xff, 0xff, 2, 0, 0, 0, 7]);
    }

    #[test]
    fn the_tech_record_is_the_files() {
        assert_eq!(std::mem::size_of::<EeTechTreeRecord>(), 0x10c);
        assert_eq!((TB_FIRST_NODE_ID, ee_sim::tech::tree_objects::PREHISTORIC_AGE), (1000, 30145));
    }
}
