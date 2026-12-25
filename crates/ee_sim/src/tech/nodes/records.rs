//! A record of the tech tree file, and the node, epoch and data made from it.

use super::*;

// ---- the tech tree file's record and the nodes' fill from it

/// One 0x10c-byte record of the tech tree file (`EETechTreeEpoch::Load` 0x1ce10e and `EETechTreeNode::Load`
/// 0x1cf370 read it into a local; was ee/EETechTreeRecord.h). Fields by offset, named after the members they fill.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EeTechTreeRecord {
    /// +0x00 (not read: the name?)
    pub label: [u8; 0x68],
    /// +0x68 -> mU08->mU4C
    pub id: i32,
    /// +0x6c -> the epoch's mL14
    pub epoch: i32,
    /// +0x70 -> the node's +0x18
    pub obsolete_epoch: i32,
    /// +0x74 -> mU08->mResearchedEvent
    pub researched_event: i32,
    /// +0x78 -> mU08->mObsoleteEvent
    pub obsolete_event: i32,
    /// +0x7c the cost of resource 3 (wood)
    pub cost3: i32,
    /// +0x80 stone
    pub cost4: i32,
    /// +0x84
    pub unused1: i32,
    /// +0x88 gold
    pub cost5: i32,
    /// +0x8c
    pub unused2: i32,
    /// +0x90 iron
    pub cost6: i32,
    /// +0x94 food
    pub cost2: i32,
    /// +0x98 -> mU08->mU58
    pub build_time: i32,
    /// +0x9c -> mU08->mU5C
    pub prerequisite1: i32,
    /// +0xa0 -> mU08->mU60
    pub prerequisite2: i32,
    /// +0xa4 -> mU08->mU64
    pub prerequisite3: i32,
    /// +0xa8 -> mU08->mSelectedObjects
    pub prerequisite4: i32,
    /// +0xac -> mU08->mUnitClass
    pub unit_class: i32,
    /// +0xb0 `EEButtonObject::Get` -> the node's button
    pub button: i32,
    /// +0xb4 -> mU08->mB7C
    pub makes_unit: u8,
    /// +0xb5 -> mU08->mB7D
    pub counts_toward_epoch: u8,
    /// +0xb6
    pub unused3: u8,
    /// +0xb7
    pub unused4: u8,
    /// +0xb8 -> mU08->mU74
    pub name_id: i32,
    /// +0xbc -> mU08->mU48
    pub kind: i32,
    /// +0xc0 -> mU08->mU38
    pub cost_resource: i32,
    /// +0xc4 -> mU08->mU3C
    pub required_statistic: i32,
    /// +0xc8 -> mU08->mRequiredStatisticValue
    pub required_statistic_value: i32,
    /// +0xcc -> mU08->mFirstNodeID
    pub calamity: i32,
    /// +0xd0 -> mU08->mHotKey
    pub hot_key: i32,
    /// +0xd4 an epoch's title string (0: 30145 + the epoch)
    pub title_id: i32,
    /// +0xd8
    pub unused6: i32,
    /// +0xdc
    pub unused7: i32,
    /// +0xe0
    pub unused8: i32,
    /// +0xe4 the node's cost factors of its second .. fifth unit class (the others 1.0f)
    pub factor1: f32,
    /// +0xe8 (third)
    pub factor2: f32,
    /// +0xec (fourth)
    pub factor3: f32,
    /// +0xf0 (fifth; the others: 1.0f)
    pub factor4: f32,
    /// +0xf4 -> mU08->mB7E
    pub show_in_editor: u8,
    /// +0xf5 -> mU08->mB7F
    pub obsoleted_by_default: u8,
    /// +0xf6 -> mU08->mHasParentalVengeance
    pub available_with_epoch: u8,
    /// +0xf7 -> mU08->mHasGroupAttack
    pub researched_with_epoch: u8,
    /// +0xf8
    pub unused9: i32,
    /// +0xfc -> the epoch's mU4C
    pub next_epoch: i32,
    /// +0x100 -> the epoch's mU40
    pub required_sol: i32,
    /// +0x104 -> the epoch's first node
    pub first_node_id: i32,
    /// +0x108 -> mU08->mU40
    pub default_unit_class: i32,
}

const _: () = assert!(std::mem::size_of::<EeTechTreeRecord>() == 268);

impl EeTechTreeRecord {
    pub(super) fn prerequisites(&self) -> [TechnologyId; 4] {
        [self.prerequisite1, self.prerequisite2, self.prerequisite3, self.prerequisite4].map(TechnologyId::new)
    }

    /// Decode a little-endian database record without copying padding or
    /// constructing an invalid Rust boolean from a noncanonical flag.
    pub fn from_db_bytes(bytes: &[u8; std::mem::size_of::<Self>()]) -> Self {
        use std::mem::offset_of;
        let word = |at: usize| bytes[at..at + 4].try_into().unwrap();
        Self {
            label: std::array::from_fn(|i| bytes[offset_of!(Self, label) + i]),
            id: i32::from_le_bytes(word(offset_of!(Self, id))),
            epoch: i32::from_le_bytes(word(offset_of!(Self, epoch))),
            obsolete_epoch: i32::from_le_bytes(word(offset_of!(Self, obsolete_epoch))),
            researched_event: i32::from_le_bytes(word(offset_of!(Self, researched_event))),
            obsolete_event: i32::from_le_bytes(word(offset_of!(Self, obsolete_event))),
            cost3: i32::from_le_bytes(word(offset_of!(Self, cost3))),
            cost4: i32::from_le_bytes(word(offset_of!(Self, cost4))),
            unused1: i32::from_le_bytes(word(offset_of!(Self, unused1))),
            cost5: i32::from_le_bytes(word(offset_of!(Self, cost5))),
            unused2: i32::from_le_bytes(word(offset_of!(Self, unused2))),
            cost6: i32::from_le_bytes(word(offset_of!(Self, cost6))),
            cost2: i32::from_le_bytes(word(offset_of!(Self, cost2))),
            build_time: i32::from_le_bytes(word(offset_of!(Self, build_time))),
            prerequisite1: i32::from_le_bytes(word(offset_of!(Self, prerequisite1))),
            prerequisite2: i32::from_le_bytes(word(offset_of!(Self, prerequisite2))),
            prerequisite3: i32::from_le_bytes(word(offset_of!(Self, prerequisite3))),
            prerequisite4: i32::from_le_bytes(word(offset_of!(Self, prerequisite4))),
            unit_class: i32::from_le_bytes(word(offset_of!(Self, unit_class))),
            button: i32::from_le_bytes(word(offset_of!(Self, button))),
            makes_unit: bytes[offset_of!(Self, makes_unit)],
            counts_toward_epoch: bytes[offset_of!(Self, counts_toward_epoch)],
            unused3: bytes[offset_of!(Self, unused3)],
            unused4: bytes[offset_of!(Self, unused4)],
            name_id: i32::from_le_bytes(word(offset_of!(Self, name_id))),
            kind: i32::from_le_bytes(word(offset_of!(Self, kind))),
            cost_resource: i32::from_le_bytes(word(offset_of!(Self, cost_resource))),
            required_statistic: i32::from_le_bytes(word(offset_of!(Self, required_statistic))),
            required_statistic_value: i32::from_le_bytes(word(offset_of!(Self, required_statistic_value))),
            calamity: i32::from_le_bytes(word(offset_of!(Self, calamity))),
            hot_key: i32::from_le_bytes(word(offset_of!(Self, hot_key))),
            title_id: i32::from_le_bytes(word(offset_of!(Self, title_id))),
            unused6: i32::from_le_bytes(word(offset_of!(Self, unused6))),
            unused7: i32::from_le_bytes(word(offset_of!(Self, unused7))),
            unused8: i32::from_le_bytes(word(offset_of!(Self, unused8))),
            factor1: f32::from_le_bytes(word(offset_of!(Self, factor1))),
            factor2: f32::from_le_bytes(word(offset_of!(Self, factor2))),
            factor3: f32::from_le_bytes(word(offset_of!(Self, factor3))),
            factor4: f32::from_le_bytes(word(offset_of!(Self, factor4))),
            show_in_editor: bytes[offset_of!(Self, show_in_editor)],
            obsoleted_by_default: bytes[offset_of!(Self, obsoleted_by_default)],
            available_with_epoch: bytes[offset_of!(Self, available_with_epoch)],
            researched_with_epoch: bytes[offset_of!(Self, researched_with_epoch)],
            unused9: i32::from_le_bytes(word(offset_of!(Self, unused9))),
            next_epoch: i32::from_le_bytes(word(offset_of!(Self, next_epoch))),
            required_sol: i32::from_le_bytes(word(offset_of!(Self, required_sol))),
            first_node_id: i32::from_le_bytes(word(offset_of!(Self, first_node_id))),
            default_unit_class: i32::from_le_bytes(word(offset_of!(Self, default_unit_class))),
        }
    }
}

impl Default for EeTechTreeRecord {
    fn default() -> Self {
        Self {
            label: [0; 0x68],
            id: 0,
            epoch: 0,
            obsolete_epoch: 0,
            researched_event: 0,
            obsolete_event: 0,
            cost3: 0,
            cost4: 0,
            unused1: 0,
            cost5: 0,
            unused2: 0,
            cost6: 0,
            cost2: 0,
            build_time: 0,
            prerequisite1: 0,
            prerequisite2: 0,
            prerequisite3: 0,
            prerequisite4: 0,
            unit_class: 0,
            button: 0,
            makes_unit: 0,
            counts_toward_epoch: 0,
            unused3: 0,
            unused4: 0,
            name_id: 0,
            kind: 0,
            cost_resource: 0,
            required_statistic: 0,
            required_statistic_value: 0,
            calamity: 0,
            hot_key: 0,
            title_id: 0,
            unused6: 0,
            unused7: 0,
            unused8: 0,
            factor1: 0.0,
            factor2: 0.0,
            factor3: 0.0,
            factor4: 0.0,
            show_in_editor: 0,
            obsoleted_by_default: 0,
            available_with_epoch: 0,
            researched_with_epoch: 0,
            unused9: 0,
            next_epoch: 0,
            required_sol: 0,
            first_node_id: 0,
            default_unit_class: 0,
        }
    }
}

/// The data both loads copy (the costs zeroed, then five of them; a flag true for a byte other than 0).
pub fn fill_data(d: &mut EeTechNodeDataFields, r: &EeTechTreeRecord) {
    d.costs = [0; 7];
    d.costs[4] = r.cost4 as i32;
    d.costs[5] = r.cost5 as i32;
    d.costs[3] = r.cost3 as i32;
    d.costs[2] = r.cost2 as i32;
    d.costs[6] = r.cost6 as i32;
    d.id = TechnologyId::new(r.id);
    d.researched_event = r.researched_event as i32;
    d.obsolete_event = r.obsolete_event as i32;
    d.build_time = r.build_time as i32;
    d.prerequisites = r.prerequisites();
    d.unit_class = ClassId::from_record(r.unit_class);
    d.makes_unit = r.makes_unit != 0;
    d.default_unit_class = ClassId::from_record(r.default_unit_class);
    d.counts_toward_epoch = r.counts_toward_epoch != 0;
    d.name_id = r.name_id as i32;
    d.kind = r.kind as i32;
    d.cost_resource = r.cost_resource as i32;
    d.required_statistic = r.required_statistic as i32;
    d.required_statistic_value = r.required_statistic_value as i32;
    d.calamity = CalamityId::from_record(r.calamity);
    d.hot_key = r.hot_key as i32;
    d.obsoleted_by_default = r.obsoleted_by_default != 0;
    d.show_in_editor = r.show_in_editor != 0;
    d.available_with_epoch = r.available_with_epoch != 0;
    d.researched_with_epoch = r.researched_with_epoch != 0;
}

/// `EETechTreeNode::Load`'s own members (without its epoch and button): the obsolete epoch, the editor flag of a node
/// obsoleted by default, the flags of its empty prerequisites, no research delay.
pub fn fill_node(n: &mut EeTechNodeFields, r: &EeTechTreeRecord) {
    n.obsolete_epoch = r.obsolete_epoch as i32;
    if r.obsoleted_by_default != 0 {
        n.scen_editor_obsoleted = true;
    }
    n.prerequisite_flags = tree::initial_prerequisite_flags(&r.prerequisites());
    n.research_delay = 0;
}

/// `EETechTreeEpoch::Load`'s own members: its epoch, obsolete epoch, the counter's target, the first node and the
/// next epoch, its title, the counter at 0 and off.
pub fn fill_epoch(n: &mut EeTechNodeFields, r: &EeTechTreeRecord) {
    n.epoch = r.epoch as i32;
    n.obsolete_epoch = r.obsolete_epoch as i32;
    n.required_sol = r.required_sol as i32;
    n.first_node_id = r.first_node_id as i32;
    n.next_epoch = r.next_epoch as i32;
    n.title_id = r.title_id as i32;
    n.current_sol = 0;
    n.is_counting_sol = false;
}

/// The constructors' values (`EETechTreeNode` 0x1cedce, `EETechTreeEpoch` 0x1cdf68): allowed, obsolete after the
/// space epoch (14), the rest 0.
pub fn node_fields_new() -> EeTechNodeFields {
    EeTechNodeFields { is_allowed: true, obsolete_epoch: 14, ..Default::default() }
}
