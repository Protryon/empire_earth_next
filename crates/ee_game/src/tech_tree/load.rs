//! Read database epochs, node data and unit-class costs. Player tree ownership
//! and save streams are handled by ee_sim::tech.

use ee_sim::ids::{TechNodeId, TechTreeId};
use ee_sim::tech::nodes::EeTechTreeRecord;
use ee_sim::tech::store;
use ee_sim::tech::tech_ids::DatabaseEntry;
use ee_sim::world::unit_class_fields::ButtonHandle;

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
