//! The tech tree's logic (`src/Empire Earth/Tech Tree`): a node's and an epoch's availability, the prerequisites,
//! the research decisions, the costs and the epoch's research counter (its "SOL": techs that count toward it), the
//! tree's checksum, `DependsOn` and `SumCosts`. The C++ nodes keep their members; they pass an [`EeTechNode`] view
//! and apply the decision that comes back (firing the events, refreshing the interface) in the C++'s order.

use crate::game_ids::ResourceType;
use crate::ids::ClassId;
use crate::ids::TechnologyId;
use crate::tech::ftol;
use crate::tech_tree_ids::{EETechKind, EETechPrerequisiteFlag as Flag};

/// `kPrerequisiteEpoch`: the epoch's bit of a node's prerequisite flags.
pub const PREREQUISITE_EPOCH: u8 = Flag::kPrerequisiteEpoch as u8;
/// The bits of the four prerequisites (`kPrerequisitePrerequisite1..4`).
pub const PREREQUISITE_BITS: [u8; 4] = [
    Flag::kPrerequisitePrerequisite1 as u8,
    Flag::kPrerequisitePrerequisite2 as u8,
    Flag::kPrerequisitePrerequisite3 as u8,
    Flag::kPrerequisitePrerequisite4 as u8,
];
/// `kPrerequisiteAll`: every bit; the node becomes available.
pub const PREREQUISITE_ALL: u8 = Flag::kPrerequisiteAll as u8;
/// What `ResearchNode` and an epoch's `Research` answer; the captures hold the number.
#[repr(i32)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ResearchResult {
    #[default]
    Researched = 0,
    /// It was researched already.
    Already = 2,
    /// It cannot be researched.
    Refused = 9,
}

/// A node's (`EETechTreeNode`, or an epoch's) state as the logic reads it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeTechNode {
    pub id: TechnologyId,
    /// `mData->mKind`
    pub kind: Option<EETechKind>,
    pub epoch: i32,
    pub obsolete_epoch: i32,
    pub research_delay: i32,
    /// 0 for none: the first epoch, which every player has.
    pub prerequisites: [TechnologyId; 4],
    pub prerequisite_flags: u8,
    pub researched: bool,
    /// `is_obsolete` (the flag; [`node_is_obsolete`] adds the obsolete epoch)
    pub obsolete: bool,
    pub available: bool,
    pub editor_obsoleted: bool,
    pub makes_unit: bool,
    pub counts_toward_epoch: bool,
    pub pad: u8,
}

/// The tree's epochs (`EETechTree`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeTechTreeState {
    pub current_epoch: i32,
    pub start_epoch: i32,
    pub end_epoch: i32,
    pub epochs_before_wonders: i32,
    /// `gEpochCount`: the ids below it are epochs (`EEIsEpochID`)
    pub epoch_count: i32,
}

/// `EEIsEpochID`.
pub fn is_epoch_id(id: TechnologyId, epoch_count: i32) -> bool {
    (0..epoch_count).contains(&id.raw())
}

/// `EETechTreeNode::GetIsObsolete`: by its flag, or because its obsolete epoch has passed.
pub fn node_is_obsolete(node: &EeTechNode, tree: &EeTechTreeState) -> bool {
    node.obsolete || node.obsolete_epoch < tree.current_epoch
}

/// `EETechTreeNode::GetIsAvailable`: researchable now. Wonders only after enough epochs of this game or in
/// its last epoch; a researched node only when it makes a unit or repeats.
pub fn node_is_available(node: &EeTechNode, tree: &EeTechTreeState) -> bool {
    node.available
        && !node_is_obsolete(node, tree)
        && !node.editor_obsoleted
        && node.epoch <= tree.current_epoch
        && (node.makes_unit || node.kind == Some(EETechKind::kTechKindRepeatable) || !node.researched)
        && (node.kind != Some(EETechKind::kTechKindWonder)
            || tree.current_epoch == tree.end_epoch
            || tree.current_epoch.wrapping_sub(tree.start_epoch) >= tree.epochs_before_wonders)
}

/// `EETechTreeEpoch::GetIsAvailable`: available, not obsolete (the flag only), not researched.
pub fn epoch_is_available(epoch: &EeTechNode) -> bool {
    epoch.available && !epoch.obsolete && !epoch.researched
}

/// The flags a node starts with (`EETechTreeNode::Load`): the bits of its empty prerequisites.
pub fn initial_prerequisite_flags(prerequisites: &[TechnologyId; 4]) -> u8 {
    let mut flags = 0;
    for (p, bit) in prerequisites.iter().zip(PREREQUISITE_BITS) {
        if *p == TechnologyId::of_epoch(0) {
            flags |= bit;
        }
    }
    flags
}

/// What `SetPrerequisite` does to a node.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeTechPrerequisite {
    /// the node's new prerequisite flags
    pub flags: u8,
    /// every prerequisite is met now: the node becomes available (the event hook, statistics series 0x16, the
    /// interface)
    pub becomes_available: bool,
}

/// `EETechTreeNode::SetPrerequisite`: satisfies the epoch or the first of the four prerequisites that is `id`; an
/// available or obsolete node is left alone.
pub fn set_prerequisite(node: &EeTechNode, id: TechnologyId, epoch_count: i32) -> EeTechPrerequisite {
    let mut flags = node.prerequisite_flags;
    if node.available || node.obsolete {
        return EeTechPrerequisite { flags, becomes_available: false };
    }
    if is_epoch_id(id, epoch_count) {
        flags |= PREREQUISITE_EPOCH;
    } else if let Some(k) = node.prerequisites.iter().position(|p| *p == id) {
        flags |= PREREQUISITE_BITS[k];
    }
    EeTechPrerequisite { flags, becomes_available: flags == PREREQUISITE_ALL }
}

/// `EETechTreeNode::ResearchNode`'s decision (before its research delay counts down).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeTechResearch {
    pub result: ResearchResult,
    /// mark it researched and fire its event
    pub research: bool,
}

/// `EETechTreeNode::ResearchNode`: a calamity, an id outside 1000..15999, an editor-obsoleted node or one with a research
/// delay is refused; a researched one (unless it repeats) is "already"; an available one is researched.
pub fn research_node(node: &EeTechNode) -> EeTechResearch {
    let possible = node.kind != Some(EETechKind::kTechKindCalamity)
        && (1000..16000).contains(&node.id.raw())
        && !node.editor_obsoleted
        && node.research_delay == 0;
    if !possible {
        EeTechResearch { result: ResearchResult::Refused, research: false }
    } else if node.researched && node.kind != Some(EETechKind::kTechKindRepeatable) {
        EeTechResearch { result: ResearchResult::Already, research: false }
    } else if node.available {
        EeTechResearch { result: ResearchResult::Researched, research: true }
    } else {
        EeTechResearch { result: ResearchResult::Refused, research: false }
    }
}

/// The research delay after a `ResearchNode` (read after the node's event ran, which may have changed it).
pub fn research_delay_after(delay: i32) -> i32 {
    if delay > 0 {
        delay - 1
    } else {
        delay
    }
}

/// `EETechTreeEpoch::Research` of the epoch itself: "already" when researched, researched ( its nodes get the epoch
/// prerequisite, its event, the tree's current epoch, the outdated nodes obsolete) when available within the tree's
/// end epoch, else refused.
pub fn research_epoch(epoch: &EeTechNode, tree: &EeTechTreeState) -> EeTechResearch {
    if epoch.researched {
        EeTechResearch { result: ResearchResult::Already, research: false }
    } else if epoch.available && epoch.id.raw() <= tree.end_epoch {
        EeTechResearch { result: ResearchResult::Researched, research: true }
    } else {
        EeTechResearch { result: ResearchResult::Refused, research: false }
    }
}

/// An epoch's research counter (`EETechTreeEpoch`: `current_sol` toward `required_sol`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeTechEpochCounter {
    pub required: i32,
    pub current: i32,
    /// `is_counting_sol`: off between a saved game's load and its applied state
    pub counting: bool,
    pub available: bool,
    pub pad: [u8; 2],
}

/// What `AddSOL` and `UpdateAvailability` do.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeTechEpochUpdate {
    /// the counter after the call
    pub current: i32,
    /// the epoch was considered at all (within the tree's end epoch, counting / the count reached)
    pub considered: bool,
    /// the epoch becomes available (its event hook and the interface)
    pub becomes_available: bool,
    pub pad: [u8; 2],
}

/// `EETechTreeEpoch::AddSOL`: one more tech toward the epoch; enough of them make it available.
pub fn add_sol(epoch_id: TechnologyId, counter: &EeTechEpochCounter, tree: &EeTechTreeState) -> EeTechEpochUpdate {
    if !(epoch_id.raw() <= tree.end_epoch) || !counter.counting {
        return EeTechEpochUpdate { current: counter.current, ..Default::default() };
    }
    let current = counter.current.wrapping_add(1);
    EeTechEpochUpdate {
        current,
        considered: true,
        becomes_available: current >= counter.required && !counter.available,
        pad: [0; 2],
    }
}

/// `EETechTreeEpoch::UpdateAvailability`: with the count reached (within the end epoch) the epoch becomes available
/// if it was not, and its nodes get the epoch prerequisite (`considered`).
pub fn update_availability(
    epoch_id: TechnologyId,
    counter: &EeTechEpochCounter,
    tree: &EeTechTreeState,
) -> EeTechEpochUpdate {
    let considered = epoch_id.raw() <= tree.end_epoch && counter.current >= counter.required;
    EeTechEpochUpdate {
        current: counter.current,
        considered,
        becomes_available: considered && !counter.available,
        pad: [0; 2],
    }
}

/// What `EETechTree::Research` does after the epoch's `Research` returned `result`: an epoch id updates statistics
/// series 0xc, a node that counts toward the next epoch adds to that epoch's counter.
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EeTechTreeResearchAfter {
    Nothing = 0,
    EpochStatistics,
    CountTowardNextEpoch,
}

/// `EETechTree::Research`'s end: `next_epoch` is the tree's current epoch + 1 before the research, `epoch_slots` the
/// tree's epochs.
pub fn tree_research_after(
    id: TechnologyId,
    result: ResearchResult,
    epoch_count: i32,
    counts_toward_epoch: Option<bool>,
    next_epoch: i32,
    epoch_slots: i32,
) -> EeTechTreeResearchAfter {
    if result == ResearchResult::Refused {
        return EeTechTreeResearchAfter::Nothing;
    }
    if is_epoch_id(id, epoch_count) {
        return EeTechTreeResearchAfter::EpochStatistics;
    }
    if counts_toward_epoch == Some(true) && next_epoch >= 0 && next_epoch < epoch_slots {
        EeTechTreeResearchAfter::CountTowardNextEpoch
    } else {
        EeTechTreeResearchAfter::Nothing
    }
}

/// The inputs of `EETechTreeNode::GetCost`. The caller reads the world's factors only where the C++ read them (the
/// unit-making fields only for a node that makes a unit).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeTechCostInput {
    /// the node's cost in the resource for the unit class (its per-class table or its own)
    pub cost: i32,
    pub scale: f32,
    pub makes_unit: bool,
    /// a wonder's (kind 4) cost grows by `epoch_cost_factor` per epoch after its own (its epoch not 0)
    pub wonder_epoch_scaled: bool,
    /// the game variant's cost set contains the unit class
    pub in_cost_set: bool,
    /// the player has the unit class's upgrade (its cost scale applies)
    pub has_upgrade: bool,
    /// the player's just-in-time manufacturing for a class with a rally point
    pub jit: bool,
    pub pad: [u8; 3],
    /// the tree's current epoch less the node's
    pub epochs_since: i32,
    /// `kWorldUnitEpochCostFactor`
    pub epoch_cost_factor: f32,
    /// the game variant's cost set factor
    pub cost_set_factor: f32,
    /// the upgrade's cost scale
    pub cost_scale: f32,
    /// `kWorldJitManufacturingCostFactor` (or its deathmatch value)
    pub jit_factor: f32,
}

/// `EETechTreeNode::GetCost`: a unit-making node scaled by the wonder epochs, the cost set and the upgrade's cost
/// scale (rounded up by 0.0001, toward zero), then the just-in-time factor (toward zero); any other node by the scale.
pub fn node_cost(input: &EeTechCostInput) -> i32 {
    let mut cost = input.cost;
    let mut scale = input.scale;
    if input.makes_unit {
        if input.wonder_epoch_scaled {
            scale *= input.epochs_since as f32 * input.epoch_cost_factor + 1.0; // (commutative: the same bits)
        }
        if input.in_cost_set {
            scale *= input.cost_set_factor;
        }
        if input.has_upgrade {
            cost = ftol(input.cost_scale * cost as f32 * scale + 0.0001);
        }
        if input.jit {
            cost = ftol(input.jit_factor * cost as f32);
        }
    } else {
        cost = ftol(cost as f32 * scale + 0.0001);
    }
    cost
}

/// `EETechTreeEpoch::GetCost`'s scale: by the game variant's factors for the first, the second or a later epoch
/// advanced in this game (`epochs_advanced`: the current less the start epoch, compared unsigned).
pub fn epoch_cost_scale(
    epochs_advanced: u32,
    later_factor: f32,
    epoch_factor: f32,
    second_factor: f32,
    first_factor: f32,
    scale: f32,
) -> f32 {
    if epochs_advanced > 1 {
        later_factor * scale
    } else if epochs_advanced > 0 {
        second_factor * (epoch_factor * scale)
    } else {
        first_factor * (epoch_factor * scale)
    }
}

/// `EETechTreeNode::Load`: the factor of the node's `k`th unit class (the record's factors 1..4; 1 for the first and
/// past the fifth).
pub fn class_cost_factor(k: u32, factors: &[f32; 4]) -> f32 {
    match k {
        1..=4 => factors[k as usize - 1],
        _ => 1.0,
    }
}

/// `EETechTreeNode::Load`: a unit class's cost table, every cost times the factor (toward zero).
pub fn class_costs(costs: &[i32; 7], factor: f32) -> [i32; 7] {
    costs.map(|c| ftol(c as f32 * factor))
}

/// One id of `EETechTree::GetChecksum`'s list (the nodes of every epoch, then the epochs).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeTechChecksumEntry {
    pub id: TechnologyId,
    pub researched: bool,
    /// `GetIsObsolete()` (the virtual: a node's adds its obsolete epoch)
    pub obsolete: bool,
    pub pad: [u8; 2],
}

/// `EETechTree::GetChecksum`: the sum of id x state (1 researched, +2 obsolete) x weight, the weight from 15 up by one
/// per id (the original's epoch count; kept for the values).
pub fn checksum(entries: &[EeTechChecksumEntry]) -> u32 {
    checksum_entries(entries.iter().copied())
}

pub(super) fn checksum_entries(entries: impl IntoIterator<Item = EeTechChecksumEntry>) -> u32 {
    let mut sum = 0u32;
    let mut weight = 15i32;
    for e in entries {
        let mut state = 0i32;
        if e.researched {
            state = 1;
        }
        if e.obsolete {
            state += 2;
        }
        sum = sum.wrapping_add(e.id.raw().wrapping_mul(state).wrapping_mul(weight) as u32);
        weight = weight.wrapping_add(1);
    }
    sum
}

/// The tree as `DependsOn` reads it: a node's own id and four prerequisites, `None` for an id with no node.
pub trait PrerequisiteView {
    fn prerequisites(&self, id: TechnologyId) -> Option<[TechnologyId; 4]>;
}

/// `EETechTreeNode::DependsOn`: whether the node `own` (with `prerequisites`) is `id` or depends on it through its
/// prerequisites. Kept quirks: a prerequisite equal to the node's own id, or one with no node, ends the walk there
/// (the later prerequisites are not looked at), and the first prerequisite is compared with `id` before that test,
/// the later ones after it.
pub fn depends_on(
    view: &dyn PrerequisiteView,
    own: TechnologyId,
    prerequisites: &[TechnologyId; 4],
    id: TechnologyId,
) -> bool {
    if id == own {
        return true;
    }
    let first = prerequisites[0];
    if id == first {
        return true;
    }
    if first == own {
        return false;
    }
    let Some(p) = view.prerequisites(first) else { return false };
    if depends_on(view, first, &p, id) {
        return true;
    }
    for &prerequisite in &prerequisites[1..] {
        if prerequisite == own {
            return false;
        }
        if id == prerequisite {
            return true;
        }
        let Some(p) = view.prerequisites(prerequisite) else { return false };
        if depends_on(view, prerequisite, &p, id) {
            return true;
        }
    }
    false
}

/// A node as `SumCosts` reads it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SumCostsNode {
    pub id: TechnologyId,
    /// the virtual `GetIsAvailable()`
    pub available: bool,
    pub researched: bool,
    /// `GetUnitClass(0)`
    pub unit_class: Option<ClassId>,
    pub prerequisites: [Option<TechnologyId>; 4],
}

/// The tree as `SumCosts` reads it, in the C++'s order of calls.
pub trait SumCostsView {
    /// `Get(id)` (the C++ dereferences it without a test: `None` ends the walk here)
    fn node(&mut self, id: TechnologyId) -> Option<SumCostsNode>;
    /// the node's virtual `GetCost(resource, unit_class, 1.0f)`
    fn cost(&mut self, id: TechnologyId, resource: ResourceType, unit_class: Option<ClassId>) -> i32;
    /// `gUnitClassTable[unit_class]->mTechnology`, `None` without the class
    fn class_technology(&mut self, unit_class: ClassId) -> Option<TechnologyId>;
}

/// `EETechTree::SumCosts`: adds the costs (resources 2..6) of the tech `id` and of every unresearched available
/// prerequisite and upgrade path to it.
pub fn sum_costs(
    view: &mut dyn SumCostsView,
    mut next: Option<TechnologyId>,
    unit_class: Option<ClassId>,
    costs: &mut [i32; 7],
) {
    while let Some(id) = next.filter(|id| id.in_range()) {
        let Some(node) = view.node(id) else { return };
        if !node.available || node.researched {
            break;
        }
        for (i, cost) in costs.iter_mut().enumerate().skip(2) {
            *cost = cost.wrapping_add(view.cost(node.id, ResourceType::new(i as i32), unit_class));
        }
        let upgrade_id = node.unit_class.and_then(|class| view.class_technology(class));
        if let Some(upgrade) = upgrade_id.and_then(|id| view.node(id)) {
            let class = upgrade.unit_class.filter(|&class| class != ClassId::default());
            if class.is_some_and(|class| view.class_technology(class) != Some(id)) {
                sum_costs(view, Some(upgrade.id), unit_class, costs);
            }
        }
        sum_costs(view, node.prerequisites[0], unit_class, costs);
        sum_costs(view, node.prerequisites[1], unit_class, costs);
        sum_costs(view, node.prerequisites[2], unit_class, costs);
        next = node.prerequisites[3];
    }
}

/// One step of `EETechTree::ResearchToEpoch` (`EeTechEpochStep::step`).
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EeTechEpochStepKind {
    /// `epochs[epoch].Unlock()`.
    Unlock = 0,
    /// `epochs[epoch].ResearchAll(false)`.
    ResearchAll,
    /// `epochs[epoch].ResearchSelf()`.
    ResearchSelf,
    /// `epochs[epoch].ResearchKind(7, true)`.
    ResearchKind7,
    /// The epoch's name for the local player (`epoch_name_id`, the interface's refresh).
    ShowName,
}

/// One step of `ResearchToEpoch`, on the epoch at index `epoch`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EeTechEpochStep {
    pub step: EeTechEpochStepKind,
    pub epoch: i32,
}

/// `EETechTree::ResearchToEpoch(epoch)` over a tree of `count` epochs: the steps in the C++'s order (none for an
/// epoch out of range); `local`: the tree is the local player's.
pub fn research_to_epoch_steps(epoch: i32, count: i32, local: bool) -> Vec<EeTechEpochStep> {
    use EeTechEpochStepKind::*;
    let mut steps = Vec::new();
    let mut push = |step, epoch| steps.push(EeTechEpochStep { step, epoch });
    // `inEpoch >= kTechEpochPrehistoric && inEpoch < this->mEpochs.size()` (the size unsigned)
    if epoch >= 0 && (epoch as u32) < count as u32 {
        if epoch != 0 {
            for i in 0..epoch {
                push(Unlock, i);
                push(ResearchAll, i);
                if i + 1 == epoch && i + 1 < count {
                    push(Unlock, i + 1);
                    push(ResearchSelf, i + 1);
                }
            }
        } else {
            push(Unlock, 0);
            push(ResearchSelf, 0);
        }
        push(ResearchKind7, epoch);
        if local {
            push(ShowName, epoch);
        }
    }
    steps
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn tree() -> EeTechTreeState {
        EeTechTreeState { current_epoch: 3, start_epoch: 1, end_epoch: 14, epochs_before_wonders: 1, epoch_count: 15 }
    }

    fn node(id: TechnologyId) -> EeTechNode {
        EeTechNode {
            id,
            epoch: 2,
            obsolete_epoch: 14,
            available: true,
            prerequisite_flags: PREREQUISITE_ALL,
            ..Default::default()
        }
    }

    /// The captures hold these numbers.
    #[test]
    fn the_results_keep_their_numbers() {
        let results = [ResearchResult::Researched, ResearchResult::Already, ResearchResult::Refused];
        assert_eq!(results.map(|result| result as i32), [0, 2, 9]);
        assert_eq!((PREREQUISITE_EPOCH, PREREQUISITE_ALL), (1, 0x1f));
        assert_eq!(PREREQUISITE_BITS, [2, 4, 8, 0x10]);
    }

    #[test]
    fn availability() {
        let t = tree();
        let n = node(TechnologyId::new(2001));
        assert!(node_is_available(&n, &t));
        assert!(!node_is_available(&EeTechNode { available: false, ..n }, &t));
        assert!(!node_is_available(&EeTechNode { obsolete: true, ..n }, &t));
        assert!(!node_is_available(&EeTechNode { obsolete_epoch: 2, ..n }, &t));
        assert!(node_is_available(&EeTechNode { obsolete_epoch: 3, ..n }, &t));
        assert!(!node_is_available(&EeTechNode { editor_obsoleted: true, ..n }, &t));
        assert!(!node_is_available(&EeTechNode { epoch: 4, ..n }, &t));
        assert!(!node_is_available(&EeTechNode { researched: true, ..n }, &t));
        assert!(node_is_available(&EeTechNode { researched: true, makes_unit: true, ..n }, &t));
        assert!(node_is_available(
            &EeTechNode { researched: true, kind: Some(EETechKind::kTechKindRepeatable), ..n },
            &t
        ));
        // wonders: after epochs_before_wonders epochs of this game, or in the last epoch
        let w = EeTechNode { kind: Some(EETechKind::kTechKindWonder), ..n };
        assert!(node_is_available(&w, &t));
        assert!(!node_is_available(&w, &EeTechTreeState { start_epoch: 3, ..t }));
        assert!(node_is_available(&w, &EeTechTreeState { start_epoch: 3, end_epoch: 3, ..t }));
        assert!(!node_is_available(&w, &EeTechTreeState { epochs_before_wonders: 3, ..t }));
        assert!(node_is_obsolete(&EeTechNode { obsolete_epoch: 2, ..n }, &t));
        assert!(epoch_is_available(&EeTechNode { obsolete_epoch: 0, ..n }));
        assert!(!epoch_is_available(&EeTechNode { researched: true, ..n }));
    }

    #[test]
    fn prerequisites() {
        let mut n = EeTechNode {
            id: TechnologyId::new(2001),
            prerequisites: [1500, 0, 1600, 0].map(TechnologyId::new),
            ..Default::default()
        };
        n.prerequisite_flags = initial_prerequisite_flags(&n.prerequisites);
        assert_eq!(n.prerequisite_flags, 4 | 0x10);
        let a = set_prerequisite(&n, TechnologyId::new(2), 15);
        assert_eq!(a, EeTechPrerequisite { flags: 0x15, becomes_available: false });
        let b = set_prerequisite(&EeTechNode { prerequisite_flags: a.flags, ..n }, TechnologyId::new(1500), 15);
        assert_eq!(b, EeTechPrerequisite { flags: 0x17, becomes_available: false });
        let c = set_prerequisite(&EeTechNode { prerequisite_flags: b.flags, ..n }, TechnologyId::new(1600), 15);
        assert_eq!(c, EeTechPrerequisite { flags: 0x1f, becomes_available: true });
        // an id that is no prerequisite changes nothing, and an available or obsolete node is left alone
        assert_eq!(set_prerequisite(&n, TechnologyId::new(1700), 15).flags, n.prerequisite_flags);
        assert_eq!(
            set_prerequisite(&EeTechNode { available: true, ..n }, TechnologyId::new(2), 15).flags,
            n.prerequisite_flags
        );
        assert_eq!(
            set_prerequisite(&EeTechNode { obsolete: true, ..n }, TechnologyId::new(2), 15).flags,
            n.prerequisite_flags
        );
        // the first prerequisite equal to the id wins: two equal prerequisites need two calls
        let d = EeTechNode { prerequisites: [1500, 1500, 0, 0].map(TechnologyId::new), prerequisite_flags: 0x19, ..n };
        assert_eq!(set_prerequisite(&d, TechnologyId::new(1500), 15).flags, 0x1b);
        // an epoch id only ever sets the epoch bit
        assert_eq!(
            set_prerequisite(
                &EeTechNode { prerequisites: [5, 0, 0, 0].map(TechnologyId::new), ..n },
                TechnologyId::new(5),
                15
            )
            .flags,
            n.prerequisite_flags | 1
        );
    }

    #[test]
    fn research_decisions() {
        let n = node(TechnologyId::new(2001));
        assert_eq!(research_node(&n), EeTechResearch { result: ResearchResult::Researched, research: true });
        assert_eq!(research_node(&EeTechNode { researched: true, ..n }).result, ResearchResult::Already);
        assert_eq!(
            research_node(&EeTechNode { researched: true, kind: Some(EETechKind::kTechKindRepeatable), ..n }),
            EeTechResearch { result: ResearchResult::Researched, research: true }
        );
        assert_eq!(research_node(&EeTechNode { available: false, ..n }).result, ResearchResult::Refused);
        assert_eq!(
            research_node(&EeTechNode { kind: Some(EETechKind::kTechKindCalamity), ..n }).result,
            ResearchResult::Refused
        );
        assert_eq!(research_node(&EeTechNode { id: TechnologyId::new(999), ..n }).result, ResearchResult::Refused);
        assert_eq!(research_node(&EeTechNode { id: TechnologyId::new(16000), ..n }).result, ResearchResult::Refused);
        assert_eq!(research_node(&EeTechNode { research_delay: 1, ..n }).result, ResearchResult::Refused);
        assert_eq!(research_node(&EeTechNode { editor_obsoleted: true, ..n }).result, ResearchResult::Refused);
        assert_eq!(research_delay_after(2), 1);
        assert_eq!(research_delay_after(0), 0);
        assert_eq!(research_delay_after(-1), -1);
        let t = tree();
        let e = EeTechNode { id: TechnologyId::new(4), available: true, ..Default::default() };
        assert_eq!(research_epoch(&e, &t), EeTechResearch { result: ResearchResult::Researched, research: true });
        assert_eq!(research_epoch(&EeTechNode { researched: true, ..e }, &t).result, ResearchResult::Already);
        assert_eq!(research_epoch(&e, &EeTechTreeState { end_epoch: 3, ..t }).result, ResearchResult::Refused);
        assert_eq!(research_epoch(&EeTechNode { available: false, ..e }, &t).result, ResearchResult::Refused);
    }

    #[test]
    fn epoch_counters() {
        let t = tree();
        let c = EeTechEpochCounter { required: 2, current: 0, counting: true, available: false, pad: [0; 2] };
        let a = add_sol(TechnologyId::new(4), &c, &t);
        assert_eq!((a.current, a.considered, a.becomes_available), (1, true, false));
        let b = add_sol(TechnologyId::new(4), &EeTechEpochCounter { current: 1, ..c }, &t);
        assert_eq!((b.current, b.becomes_available), (2, true));
        assert!(
            !add_sol(TechnologyId::new(4), &EeTechEpochCounter { current: 1, available: true, ..c }, &t)
                .becomes_available
        );
        assert_eq!(add_sol(TechnologyId::new(4), &EeTechEpochCounter { counting: false, ..c }, &t).current, 0);
        assert_eq!(add_sol(TechnologyId::new(15), &c, &t).current, 0);
        let u = update_availability(TechnologyId::new(4), &EeTechEpochCounter { current: 2, ..c }, &t);
        assert!(u.considered && u.becomes_available);
        assert!(!update_availability(TechnologyId::new(4), &c, &t).considered);
        assert!(
            !update_availability(TechnologyId::new(4), &EeTechEpochCounter { current: 2, available: true, ..c }, &t)
                .becomes_available
        );
        assert!(
            update_availability(TechnologyId::new(4), &EeTechEpochCounter { current: 2, available: true, ..c }, &t)
                .considered
        );
        assert_eq!(
            tree_research_after(TechnologyId::new(3), ResearchResult::Researched, 15, None, 4, 15),
            EeTechTreeResearchAfter::EpochStatistics
        );
        assert_eq!(
            tree_research_after(TechnologyId::new(3), ResearchResult::Already, 15, None, 4, 15),
            EeTechTreeResearchAfter::EpochStatistics
        );
        assert_eq!(
            tree_research_after(TechnologyId::new(3), ResearchResult::Refused, 15, None, 4, 15),
            EeTechTreeResearchAfter::Nothing
        );
        assert_eq!(
            tree_research_after(TechnologyId::new(2001), ResearchResult::Researched, 15, Some(true), 4, 15),
            EeTechTreeResearchAfter::CountTowardNextEpoch
        );
        assert_eq!(
            tree_research_after(TechnologyId::new(2001), ResearchResult::Researched, 15, Some(true), 15, 15),
            EeTechTreeResearchAfter::Nothing
        );
        assert_eq!(
            tree_research_after(TechnologyId::new(2001), ResearchResult::Researched, 15, Some(false), 4, 15),
            EeTechTreeResearchAfter::Nothing
        );
        assert_eq!(
            tree_research_after(TechnologyId::new(2001), ResearchResult::Researched, 15, None, 4, 15),
            EeTechTreeResearchAfter::Nothing
        );
    }

    #[test]
    fn costs() {
        let plain = EeTechCostInput { cost: 100, scale: 1.0, ..Default::default() };
        assert_eq!(node_cost(&plain), 100);
        assert_eq!(node_cost(&EeTechCostInput { scale: 0.75, ..plain }), 75);
        assert_eq!(node_cost(&EeTechCostInput { cost: 3, scale: 0.7, ..plain }), 2); // 2.1000001
        let unit = EeTechCostInput { makes_unit: true, has_upgrade: true, cost_scale: 0.9, ..plain };
        assert_eq!(node_cost(&unit), 90);
        assert_eq!(node_cost(&EeTechCostInput { has_upgrade: false, ..unit }), 100);
        assert_eq!(
            node_cost(&EeTechCostInput { wonder_epoch_scaled: true, epochs_since: 2, epoch_cost_factor: 0.5, ..unit }),
            180
        );
        assert_eq!(node_cost(&EeTechCostInput { in_cost_set: true, cost_set_factor: 2.0, ..unit }), 180);
        assert_eq!(node_cost(&EeTechCostInput { jit: true, jit_factor: 1.25, ..unit }), 112); // 112.5
        assert_eq!(epoch_cost_scale(0, 9.0, 2.0, 3.0, 0.5, 1.0), 1.0);
        assert_eq!(epoch_cost_scale(1, 9.0, 2.0, 3.0, 0.5, 1.0), 6.0);
        assert_eq!(epoch_cost_scale(2, 9.0, 2.0, 3.0, 0.5, 1.0), 9.0);
        assert_eq!(epoch_cost_scale(u32::MAX, 9.0, 2.0, 3.0, 0.5, 1.0), 9.0);
        assert_eq!(class_cost_factor(0, &[2.0, 3.0, 4.0, 5.0]), 1.0);
        assert_eq!(class_cost_factor(1, &[2.0, 3.0, 4.0, 5.0]), 2.0);
        assert_eq!(class_cost_factor(4, &[2.0, 3.0, 4.0, 5.0]), 5.0);
        assert_eq!(class_cost_factor(5, &[2.0, 3.0, 4.0, 5.0]), 1.0);
        assert_eq!(class_costs(&[0, 1, 10, 25, 33, 7, 100], 1.5), [0, 1, 15, 37, 49, 10, 150]);
    }

    #[test]
    fn checksum_weights_by_position() {
        let e = |id, researched, obsolete| EeTechChecksumEntry { id, researched, obsolete, pad: [0; 2] };
        assert_eq!(checksum(&[]), 0);
        assert_eq!(checksum(&[e(TechnologyId::new(1000), true, false)]), 15_000);
        assert_eq!(
            checksum(&[e(TechnologyId::new(1000), false, false), e(TechnologyId::new(1001), true, true)]),
            1001 * 3 * 16
        );
        assert_eq!(checksum(&[e(TechnologyId::new(1000), false, true)]), 2 * 15_000);
        // wrapping
        let big: Vec<_> = (0..2000).map(|i| e(TechnologyId::new(15_000 + i), true, true)).collect();
        let mut want = 0u32;
        for (k, x) in big.iter().enumerate() {
            want = want.wrapping_add((i64::from(x.id.raw()) * 3 * (15 + k as i64)) as u32);
        }
        assert_eq!(checksum(&big), want);
    }

    struct Tree(BTreeMap<i32, [i32; 4]>);
    impl PrerequisiteView for Tree {
        fn prerequisites(&self, id: TechnologyId) -> Option<[TechnologyId; 4]> {
            self.0.get(&id.raw()).map(|ids| ids.map(TechnologyId::new))
        }
    }

    #[test]
    fn depends_on_walks_the_prerequisites_with_the_cs_quirks() {
        let t = Tree(BTreeMap::from([
            (0, [0, 0, 0, 0]),
            (1, [0, 0, 0, 0]),
            (1000, [0, 0, 0, 0]),
            (1001, [1000, 0, 0, 0]),
            (1002, [1001, 1003, 0, 0]),
            (1003, [0, 0, 0, 0]),
            (1004, [9999, 1003, 0, 0]), // a missing first prerequisite ends the walk
            (1005, [1005, 1003, 0, 0]), // so does the node's own id
            (1006, [0, 1004, 0, 0]),
        ]));
        let d = |own: i32, id: i32| {
            depends_on(&t, TechnologyId::new(own), &t.0[&own].map(TechnologyId::new), TechnologyId::new(id))
        };
        assert!(d(1002, 1002));
        assert!(d(1002, 1001));
        assert!(d(1002, 1000));
        assert!(d(1002, 1003));
        assert!(d(1002, 0));
        assert!(!d(1002, 1));
        assert!(d(1004, 9999));
        assert!(!d(1004, 1003));
        assert!(!d(1005, 1003));
        assert!(d(1006, 9999));
        assert!(!d(1006, 1003));
        assert!(!d(1000, 1));
    }

    struct Costs {
        nodes: BTreeMap<TechnologyId, SumCostsNode>,
        technology: BTreeMap<ClassId, TechnologyId>,
        calls: Vec<(TechnologyId, i32)>,
    }
    impl SumCostsView for Costs {
        fn node(&mut self, id: TechnologyId) -> Option<SumCostsNode> {
            self.nodes.get(&id).copied()
        }
        fn cost(&mut self, id: TechnologyId, resource: ResourceType, _unit_class: Option<ClassId>) -> i32 {
            self.calls.push((id, resource.raw()));
            id.raw() - 1000 + resource.raw()
        }
        fn class_technology(&mut self, unit_class: ClassId) -> Option<TechnologyId> {
            self.technology.get(&unit_class).copied()
        }
    }

    #[test]
    fn sum_costs_adds_every_open_prerequisite() {
        let t = TechnologyId::new;
        let n = |id, available, researched, unit_class: u16, prerequisites: [i32; 4]| SumCostsNode {
            id: t(id),
            available,
            researched,
            unit_class: Some(ClassId::new(unit_class)),
            prerequisites: prerequisites.map(TechnologyId::from_record),
        };
        let mut v = Costs {
            nodes: BTreeMap::from([
                (t(0), n(0, false, true, 0, [0; 4])),
                (t(1010), n(1010, true, false, 7, [1020, 0, 0, 1030])),
                (t(1020), n(1020, true, false, 0, [0; 4])),
                (t(1030), n(1030, true, true, 0, [0; 4])),
                // 1040: the upgrade of class 7 into class 8, whose technology is 1050
                (t(1040), n(1040, true, false, 8, [0; 4])),
            ]),
            technology: BTreeMap::from([(ClassId::new(7), t(1040)), (ClassId::new(8), t(1050))]),
            calls: Vec::new(),
        };
        let class = Some(ClassId::new(7));
        let mut costs = [0; 7];
        sum_costs(&mut v, Some(t(1010)), class, &mut costs);
        // 1010, then its upgrade path 1040, then prerequisite 1020; 1030 is researched
        assert_eq!(
            v.calls.iter().map(|c| c.0).collect::<Vec<_>>(),
            [1010; 5].iter().chain(&[1040; 5]).chain(&[1020; 5]).copied().map(t).collect::<Vec<_>>()
        );
        assert_eq!(
            costs,
            [0, 0, 10 + 40 + 20 + 6, 10 + 40 + 20 + 9, 10 + 40 + 20 + 12, 10 + 40 + 20 + 15, 10 + 40 + 20 + 18]
        );
        // a missing node ends the walk
        let mut costs = [0; 7];
        sum_costs(&mut v, Some(t(1099)), class, &mut costs);
        assert_eq!(costs, [0; 7]);
        sum_costs(&mut v, None, class, &mut costs);
        sum_costs(&mut v, Some(t(-1)), class, &mut costs);
        assert_eq!(costs, [0; 7]);
    }
    #[test]
    fn research_to_epoch_walks_every_epoch_below_then_the_kind_7_nodes() {
        use EeTechEpochStepKind::*;
        let s = |step, epoch| EeTechEpochStep { step, epoch };
        assert_eq!(research_to_epoch_steps(0, 5, false), vec![s(Unlock, 0), s(ResearchSelf, 0), s(ResearchKind7, 0)]);
        assert_eq!(
            research_to_epoch_steps(2, 5, true),
            vec![
                s(Unlock, 0),
                s(ResearchAll, 0),
                s(Unlock, 1),
                s(ResearchAll, 1),
                s(Unlock, 2),
                s(ResearchSelf, 2),
                s(ResearchKind7, 2),
                s(ShowName, 2)
            ]
        );
        // out of range: nothing
        assert!(research_to_epoch_steps(5, 5, true).is_empty());
        assert!(research_to_epoch_steps(-1, 5, true).is_empty());
        // the last epoch
        let last = research_to_epoch_steps(4, 5, false);
        assert_eq!(last.len(), 2 * 4 + 2 + 1);
        assert_eq!(last[last.len() - 1], s(ResearchKind7, 4));
    }
}

/// `EETechTreeEpoch::Unlock`'s step for one of the epoch's nodes.
#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EeTechUnlockAction {
    /// An obsolete node is left alone.
    Nothing = 0,
    /// `MakeAvailable()`: the node comes with the epoch (`available_with_epoch`).
    MakeAvailable = 1,
    /// `SetPrerequisite(epoch)`: the epoch is one of its prerequisites.
    SetPrerequisite = 2,
}

/// `EETechTreeEpoch::Unlock`: what one node gets (asked per node as the walk reaches it: an earlier node's step may
/// change the tree).
pub fn unlock_action(node: &EeTechNode, tree: &EeTechTreeState, available_with_epoch: bool) -> EeTechUnlockAction {
    if node_is_obsolete(node, tree) {
        EeTechUnlockAction::Nothing
    } else if available_with_epoch {
        EeTechUnlockAction::MakeAvailable
    } else {
        EeTechUnlockAction::SetPrerequisite
    }
}

/// `EETechTreeEpoch::ResearchAll`: whether a node is researched with its epoch (`researched_with_epoch`, or every
/// node when asked).
pub fn research_all_takes(researched_with_epoch: bool, all_nodes: bool) -> bool {
    researched_with_epoch || all_nodes
}

#[cfg(test)]
mod unlock_tests {
    use super::*;

    #[test]
    fn unlock_skips_the_obsolete_and_makes_the_rest_available_or_waiting() {
        let tree = EeTechTreeState { current_epoch: 4, ..Default::default() };
        let node = EeTechNode { obsolete_epoch: 9, ..Default::default() };
        assert_eq!(unlock_action(&node, &tree, true), EeTechUnlockAction::MakeAvailable);
        assert_eq!(unlock_action(&node, &tree, false), EeTechUnlockAction::SetPrerequisite);
        let flagged = EeTechNode { obsolete: true, ..node };
        assert_eq!(unlock_action(&flagged, &tree, true), EeTechUnlockAction::Nothing);
        // past its obsolete epoch
        let outdated = EeTechNode { obsolete_epoch: 3, ..node };
        assert_eq!(unlock_action(&outdated, &tree, false), EeTechUnlockAction::Nothing);
        assert!(research_all_takes(true, false));
        assert!(research_all_takes(false, true));
        assert!(!research_all_takes(false, false));
    }
}
/// `EETechTreeEpoch::ResearchKind`: whether a node of `node_kind` is researched for `kind` (only those researched
/// with the epoch when asked).
pub fn research_kind_takes(
    node_kind: Option<EETechKind>,
    kind: EETechKind,
    epoch_only: bool,
    researched_with_epoch: bool,
) -> bool {
    node_kind == Some(kind) && (!epoch_only || researched_with_epoch)
}

/// `EETechTreeEpoch::ObsoleteOutdatedNodes`: whether a node not yet obsolete is past its obsolete epoch.
pub fn node_is_outdated(obsolete: bool, obsolete_epoch: i32, current_epoch: i32) -> bool {
    !obsolete && obsolete_epoch < current_epoch
}

/// `EETechTreeEpoch::MakeObsolete(id)`'s choice.
#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EeTechMakeObsolete {
    /// Another id: the epoch's node with it (if any) is made obsolete.
    Node = 1,
    /// The epoch itself, still ahead and not obsolete: obsoleted (its event fires, the interface refreshes).
    Epoch = 2,
    /// The epoch itself, obsolete already or reached: nothing.
    Nothing = 3,
}

pub fn epoch_make_obsolete(
    epoch_id: TechnologyId,
    id: TechnologyId,
    epoch_obsolete: bool,
    current_epoch: i32,
) -> EeTechMakeObsolete {
    if id != epoch_id {
        EeTechMakeObsolete::Node
    } else if !epoch_obsolete && current_epoch < id.raw() {
        EeTechMakeObsolete::Epoch
    } else {
        EeTechMakeObsolete::Nothing
    }
}

/// `EETechTreeEpoch::GetBuildTime`: the epoch's research time, half of it (the C division) for a computer player
/// (`IsHuman()` other than 1).
pub fn epoch_build_time(is_human: i32, build_time: i32) -> i32 {
    if is_human == 1 {
        build_time
    } else {
        build_time / 2
    }
}

/// `EETechTree::SetEpoch`'s test: an epoch of the tree, never back.
pub fn set_epoch_allowed(epoch: i32, epoch_count: i32, current_epoch: i32) -> bool {
    epoch >= 0 && epoch < epoch_count && epoch >= current_epoch
}

/// `EETechTree::AdvanceEpoch`: the next epoch unless past the end epoch.
pub fn advance_epoch(current_epoch: i32, end_epoch: i32) -> Option<i32> {
    let next = current_epoch.wrapping_add(1);
    if next <= end_epoch {
        Some(next)
    } else {
        None
    }
}

/// `EETechTree::SetNodeAvailable`: a node's availability is set only while it has no research delay.
pub fn node_availability_settable(research_delay: i32) -> bool {
    research_delay == 0
}

#[cfg(test)]
mod walk_tests {
    use super::*;

    #[test]
    fn the_walks_and_the_epoch_steps() {
        use EETechKind as Kind;
        assert!(research_kind_takes(Some(Kind::kTechKindUpgrade), Kind::kTechKindUpgrade, true, true));
        assert!(!research_kind_takes(Some(Kind::kTechKindUpgrade), Kind::kTechKindUpgrade, true, false));
        assert!(research_kind_takes(Some(Kind::kTechKindUpgrade), Kind::kTechKindUpgrade, false, false));
        assert!(!research_kind_takes(Some(Kind::kTechKindWall), Kind::kTechKindUpgrade, false, true));
        assert!(node_is_outdated(false, 3, 4));
        assert!(!node_is_outdated(false, 4, 4));
        assert!(!node_is_outdated(true, 3, 4));
        assert_eq!(
            epoch_make_obsolete(TechnologyId::new(5), TechnologyId::new(120), false, 2),
            EeTechMakeObsolete::Node
        );
        assert_eq!(
            epoch_make_obsolete(TechnologyId::new(5), TechnologyId::new(5), false, 2),
            EeTechMakeObsolete::Epoch
        );
        assert_eq!(
            epoch_make_obsolete(TechnologyId::new(5), TechnologyId::new(5), true, 2),
            EeTechMakeObsolete::Nothing
        );
        assert_eq!(
            epoch_make_obsolete(TechnologyId::new(5), TechnologyId::new(5), false, 5),
            EeTechMakeObsolete::Nothing
        );
        assert_eq!(epoch_build_time(1, 61), 61);
        assert_eq!(epoch_build_time(0, 61), 30);
        assert_eq!(epoch_build_time(2, -61), -30);
        assert!(set_epoch_allowed(3, 15, 3));
        assert!(!set_epoch_allowed(2, 15, 3));
        assert!(!set_epoch_allowed(15, 15, 3));
        assert!(!set_epoch_allowed(-1, 15, -2));
        assert_eq!(advance_epoch(3, 4), Some(4));
        assert_eq!(advance_epoch(4, 4), None);
        assert!(node_availability_settable(0));
        assert!(!node_availability_settable(2));
    }
}
