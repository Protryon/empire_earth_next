//! Read database epochs, node data and unit-class costs. Player tree ownership
//! and save streams are handled by ee_sim::tech.

use ee_sim::ids::{ButtonHandle, ClassId, TechTreeId};
use ee_sim::tech::nodes::EeTechTreeRecord;
use ee_sim::tech::tech_ids::DatabaseEntry;

use ee_base::fs::{FsFile as _, GameFile, ResultCode as _};

/// `kErrorOK`.
const TB_OK: i64 = 0;
/// `kTechFirstNodeID`: the first id of a node (an epoch's ids are below).
const TB_FIRST_NODE_ID: i32 = 1000;

/// Read the complete entry before borrowing the database. As in the original,
/// the class count supplies the status, even if a later class read fails.
fn read_record(data: &ee_data::tables::SimulationData, f: &mut GameFile) -> (DatabaseEntry, i64) {
    let mut bytes = [0; std::mem::size_of::<EeTechTreeRecord>()];
    let _ = f.read_text(&mut bytes);
    let record = EeTechTreeRecord::from_db_bytes(&bytes);
    let mut count: u32 = 0;
    let result = i64::from(f.read_u32().store_in(&mut count));
    // Each class keeps its place, on which its price depends. The compiled table names only rows that are there.
    let classes = (0..count)
        .map(|_| {
            let mut class = 0;
            f.read_u32().store_in(&mut class);
            ClassId::from_record(class as i32).unwrap_or_default()
        })
        .collect();
    let button = ButtonHandle::from_index(data, record.button);
    (DatabaseEntry { record, classes, button }, result)
}

/// Each allocation precedes its file reads. File callbacks run
/// outside the database borrow. A failed node still receives its record before
/// Unload, but is never indexed by the epoch.
pub(super) fn load_epoch(
    _cell: &crate::sim_world::WorldCell,
    tree: TechTreeId,
    index: usize,
    file: &mut GameFile,
    sim_world: &mut ee_sim::World,
) -> i64 {
    let (epoch, data) = {
        let w = &mut *sim_world;
        (w.tech_mut().prepare_epoch(tree, index), w.data().clone())
    };
    let mut node_count = 0;
    file.read_u32().store_in(&mut node_count);
    let (entry, mut result) = read_record(&data, file);
    let epoch_id = entry.record.id;
    ({
        let w = &mut *sim_world;
        w.tech_mut().load_database_epoch(epoch, entry)
    });
    for _ in 0..node_count {
        if result != TB_OK {
            break;
        }
        let node = {
            let w = &mut *sim_world;
            w.tech_mut().prepare_node(epoch)
        };
        let (entry, status) = read_record(&data, file);
        result = status as i32 as i64;
        let valid = result == TB_OK && entry.record.id >= TB_FIRST_NODE_ID;
        ({
            let w = &mut *sim_world;
            let s = w.tech_mut();
            s.load_database_node(node, entry);
            if valid {
                s.index_database_node(epoch, epoch_id, node);
            } else {
                w.discard_database_node(node);
            }
        });
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tech_record_is_the_files() {
        assert_eq!(std::mem::size_of::<EeTechTreeRecord>(), 0x10c);
        assert_eq!((TB_FIRST_NODE_ID, ee_base::string_ids::IDS_PREHISTORIC_AGE), (1000, 30145));
    }
}
