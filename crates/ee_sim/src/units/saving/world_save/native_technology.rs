//! Validate current saved technology IDs and epoch counters before any
//! catalog is published. Each compiled epoch owns a row and a node list,
//! and every row in turn carries a class list.
use crate::ids::ClassId;
use crate::ids::TechnologyId;
use crate::{
    ids::{ButtonHandle, TechTreeId},
    tech::{
        nodes::{EeTechTreeRecord, EeTechTreeSaved},
        tech_ids::DatabaseEntry,
    },
    units::save_prim::NativeFields,
};
use std::collections::BTreeSet;

pub struct NativeTechnologies {
    blocks: Vec<Epoch>,
    ids: BTreeSet<i32>,
}

struct Epoch {
    epoch: Entry,
    nodes: Vec<Entry>,
}

struct Entry {
    record: EeTechTreeRecord,
    classes: Vec<ClassId>,
}

impl Entry {
    fn read(file: &mut NativeFields<'_>) -> Result<Self, &'static str> {
        let bytes = file.take::<{ std::mem::size_of::<EeTechTreeRecord>() }>().ok_or("short technology record")?;
        let record = EeTechTreeRecord::from_db_bytes(&bytes);
        let mut classes = Vec::new();
        for _ in 0..file.number()? {
            classes.push(ClassId::from_record(file.number()? as i32).ok_or("a technology's unit type")?);
        }
        Ok(Self { record, classes })
    }

    fn bind(&self, world: &crate::World) -> DatabaseEntry {
        DatabaseEntry {
            record: self.record,
            classes: self.classes.clone(),
            button: ButtonHandle::from_index(world.data(), self.record.button),
        }
    }
}

impl NativeTechnologies {
    /// Consume the dbtechtree stream compiled by the same content reader
    /// as dbobjects. IDs below 1000 are reserved for the epochs.
    pub fn decode(bytes: &[u8]) -> Result<Self, &'static str> {
        let mut file = NativeFields(bytes);
        let mut ids = BTreeSet::new();
        let mut blocks = Vec::new();
        while !file.0.is_empty() {
            let count = file.number()?;
            let epoch = Entry::read(&mut file)?;
            if blocks.len() >= 1000 || epoch.record.id != blocks.len() as i32 {
                return Err("invalid technology epoch");
            }
            ids.insert(epoch.record.id);
            let mut nodes = Vec::new();
            for _ in 0..count {
                let node = Entry::read(&mut file)?;
                let id = node.record.id;
                // The compiler emits unoccupied slots too. As in load_epoch
                // only node IDs starting at 1000 enter the technology index.
                if id >= 1000 && !ids.insert(id) {
                    return Err("duplicate technology node");
                }
                nodes.push(node);
            }
            blocks.push(Epoch { epoch, nodes });
        }
        if blocks.is_empty() {
            return Err("missing technology epochs");
        }
        Ok(Self { blocks, ids })
    }

    pub fn epochs(&self) -> i32 {
        self.blocks.len() as i32
    }

    /// Build the database before unit classes. Even empty node slots pass
    /// through allocation and retirement, preserving live arena generations.
    /// Reject a second install before changing an existing technology tree.
    pub fn install(&self, world: &mut crate::World) -> Result<TechTreeId, &'static str> {
        if world.tech().existing_global_tree().is_some()
            || world.tech().node_count() != 0
            || world.tech().data_count() != 0
            || !world.unit_classes().is_empty()
        {
            return Err("technology database requires an empty world");
        }
        let tree = world.tech_mut().global_tree();
        world.tech_mut().begin_database();
        for (index, block) in self.blocks.iter().enumerate() {
            let epoch = world.tech_mut().prepare_epoch(tree, index);
            let row = block.epoch.bind(world);
            world.tech_mut().load_database_epoch(epoch, row);
            for entry in &block.nodes {
                let node = world.tech_mut().prepare_node(epoch);
                let row = entry.bind(world);
                world.tech_mut().load_database_node(node, row);
                if entry.record.id >= 1000 {
                    world.tech_mut().index_database_node(epoch, block.epoch.record.id, node);
                } else {
                    world.discard_database_node(node);
                }
            }
        }
        world.tech_mut().finish_database(tree, self.epochs());
        Ok(tree)
    }
}

/// Research flags and counters in the same pending form as tree_load.
/// They are not applied until the player's linked technology tree exists.
pub struct NativeResearch {
    pub before_wonders: i32,
    pub current: i32,
    pub start: i32,
    pub end: i32,
    pub saved: EeTechTreeSaved,
}

impl NativeResearch {
    pub fn read(bytes: &mut &[u8], catalog: &NativeTechnologies) -> Result<Self, &'static str> {
        let mut file = NativeFields(bytes);
        let epochs = file.number()? as i32;
        if epochs != catalog.epochs() {
            return Err("technology epoch count mismatch");
        }
        let before_wonders = file.number()? as i32;
        let mut saved = EeTechTreeSaved::default();
        let mut seen = BTreeSet::new();
        for _ in 0..file.number()? {
            let id = file.number()? as i32;
            if !catalog.ids.contains(&id) || !seen.insert(id) {
                return Err("unknown or duplicate saved technology");
            }
            if file.flag()? {
                saved.researched.push(TechnologyId::new(id))
            }
            if file.flag()? {
                saved.obsolete.push(TechnologyId::new(id))
            }
            if file.flag()? {
                saved.editor_obsoleted.push(TechnologyId::new(id))
            }
        }
        let current = file.number()? as i32;
        let start = file.number()? as i32;
        let end = file.number()? as i32;
        if start < 0 || current < start || current > end || end >= epochs {
            return Err("invalid saved epoch range");
        }
        for index in 0..epochs {
            saved.sols.push((TechnologyId::of_epoch(index), file.number()? as i32));
        }
        // The live loader prepends the researched epochs even if the
        // current epoch also occurred in the saved ID list.
        saved.researched.splice(..0, (0..=current).map(TechnologyId::of_epoch));
        *bytes = file.0;
        Ok(Self { before_wonders, current, start, end, saved })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn row(data: &mut Vec<u8>, id: i32) {
        let mut row = [0; std::mem::size_of::<EeTechTreeRecord>()];
        let at = std::mem::offset_of!(EeTechTreeRecord, id);
        row[at..at + 4].copy_from_slice(&id.to_le_bytes());
        data.extend(row);
        data.extend(1u32.to_le_bytes());
        data.extend(88u32.to_le_bytes());
    }
    #[test]
    fn database_installs_real_nodes_and_discards_unoccupied_slots_once() {
        let mut table = 2u32.to_le_bytes().to_vec();
        row(&mut table, 0);
        row(&mut table, -1);
        row(&mut table, 1023);
        let db = NativeTechnologies::decode(&table).unwrap();
        let mut world = crate::World::new();
        let tree = db.install(&mut world).unwrap();
        let node = world.tech().tree_get(tree, TechnologyId::new(1023)).unwrap();
        assert_eq!(world.tech().node_data(node).unwrap().unit_classes(), &[ClassId::new(88)]);
        assert_eq!(world.tech().fields(node).epoch, 0);
        assert_eq!((world.tech().node_count(), world.tech().data_count()), (2, 2));
        assert!(db.install(&mut world).is_err());
        assert_eq!(world.tech().tree_get(tree, TechnologyId::new(1023)), Some(node));
    }

    #[test]
    fn epochs_and_saved_flags_bind_to_the_matching_database_only() {
        let mut table = 1u32.to_le_bytes().to_vec();
        row(&mut table, 0);
        row(&mut table, 1055);
        assert!(NativeTechnologies::decode(&table[..table.len() - 1]).is_err());
        let catalog = NativeTechnologies::decode(&table).unwrap();
        let mut data: Vec<_> = [1u32, 1, 2, 1055].into_iter().flat_map(u32::to_le_bytes).collect();
        data.extend([1, 0, 1]);
        data.extend(0u32.to_le_bytes());
        data.extend([1, 0, 0]);
        data.extend([0u32, 0, 0, 29, 41].into_iter().flat_map(u32::to_le_bytes));
        let mut input = data.as_slice();
        let research = NativeResearch::read(&mut input, &catalog).unwrap();
        assert_eq!(research.saved.researched, [0, 1055, 0].map(TechnologyId::new));
        assert_eq!(research.saved.editor_obsoleted, [1055].map(TechnologyId::new));
        assert_eq!(research.saved.sols, [(TechnologyId::new(0), 29)]);
        assert_eq!(input, &41u32.to_le_bytes());
        for (offset, value) in [(0, 2), (12, 1056), (19, 1055), (26, 1)] {
            let mut bad = data.clone();
            bad[offset..offset + 4].copy_from_slice(&u32::to_le_bytes(value));
            let mut input = bad.as_slice();
            assert!(NativeResearch::read(&mut input, &catalog).is_err());
            assert_eq!(input, bad);
        }
    }
}
