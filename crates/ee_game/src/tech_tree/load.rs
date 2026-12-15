//! Read database epochs, node data and unit-class costs. Player tree ownership
//! and save streams are handled by ee_sim::tech.
#![allow(clippy::not_unsafe_ptr_arg_deref, clippy::missing_safety_doc)]

use std::cell::Cell;
use std::ffi::c_void;

use ee_sim::ids::{TechNodeId, TechTreeId};
use ee_sim::tech::ffi::ee_tech_needs_unit_media;
use ee_sim::tech::nodes::{EeTechNodeDataFields, EeTechNodeFields, EeTechTreeRecord};
use ee_sim::tech::nodes_capture::ee_tech_capture_node_walk;
use ee_sim::tech::store;
use ee_sim::tech::tech_ids::DatabaseEntry;
use ee_sim::world::unit_class_fields::ButtonHandle;

use super::host::ee_gamecpp_tech_sum_costs;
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

/// Read the complete entry before borrowing the database. As in the original,
/// the class count supplies the status, even if a later class read fails.
fn read_record(f: Pf) -> (DatabaseEntry, i64) {
    let mut bytes = [0; std::mem::size_of::<EeTechTreeRecord>()];
    f.read_chars(&mut bytes);
    let record = EeTechTreeRecord::from_db_bytes(&bytes);
    let mut count: u32 = 0;
    let result = f.read_ulong(&mut count);
    // each class read in place (its read's result ignored, as the original's)
    let mut classes: Vec<u32> = vec![0; count as usize];
    for class in classes.iter_mut() {
        f.read_ulong(class);
    }
    let button = ButtonHandle::from_index(record.mButton);
    (DatabaseEntry { record, classes, button }, result)
}

/// Each allocation precedes its file reads. File callbacks and cleanup run
/// outside the database borrow. A failed node still receives its record before
/// Unload, but is never indexed by the epoch.
pub(super) fn load_epoch(tree: TechTreeId, index: usize, file: Pf) -> i64 {
    let epoch = store::with_mut(|s| s.prepare_epoch(tree, index));
    let mut node_count = 0;
    file.read_ulong(&mut node_count);
    let (entry, mut result) = read_record(file);
    let epoch_id = entry.record.mID;
    store::with_mut(|s| s.load_database_epoch(epoch, entry));
    for _ in 0..node_count {
        if result != TB_OK {
            break;
        }
        let node = store::with_mut(|s| s.prepare_node(epoch));
        let (entry, status) = read_record(file);
        result = status as i32 as i64;
        let valid = result == TB_OK && entry.record.mID >= TB_FIRST_NODE_ID;
        store::with_mut(|s| {
            s.load_database_node(node, entry);
            if valid {
                s.index_database_node(epoch, epoch_id, node);
            }
        });
        if !valid {
            ee_gamecpp_tech_node_unload(node);
            ee_sim::tech::tree_objects::delete_node(node);
        }
    }
    result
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
