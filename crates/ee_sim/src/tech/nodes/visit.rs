//! Completed operations on the technology tree. Only the capture maps
//! these to TNWK header words and chooses whether a node follows the steps.

use super::{EETechKind, EeTechMakeObsolete, EeTechUnlockAction, TechNodeId, TechnologyId};

/// The action chosen for one member of an epoch walk.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MemberAction {
    Obsolete,
    MakeAvailable,
    SetPrerequisite,
    Research,
}

impl MemberAction {
    pub(in crate::tech) fn trace(self) -> i32 {
        match self {
            Self::Obsolete | Self::Research => 1,
            Self::MakeAvailable => EeTechUnlockAction::MakeAvailable as i32,
            Self::SetPrerequisite => EeTechUnlockAction::SetPrerequisite as i32,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ObsoleteChange {
    Cleared,
    AlreadySet,
    Set,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AvailabilityChange {
    Missing,
    Set(TechNodeId),
    Delayed(TechNodeId),
}

#[derive(Clone, Copy, Debug)]
pub enum TechVisit {
    Unlock { node: TechNodeId, id: TechnologyId },
    ResearchAll { node: TechNodeId, id: TechnologyId, all_nodes: bool },
    ResearchKind { node: TechNodeId, kind: EETechKind, epoch_only: bool },
    ObsoleteOutdated { node: TechNodeId, epoch: i32 },
    MakeObsolete { node: TechNodeId, id: TechnologyId, action: Option<EeTechMakeObsolete> },
    SetObsolete { node: TechNodeId, change: ObsoleteChange },
    SetEpoch { epoch: i32, changed: bool },
    AdvanceEpoch { next: i32, end: i32, advanced: bool },
    SetAvailable { id: TechnologyId, value: bool, change: AvailabilityChange },
}

impl TechVisit {
    /// TNWK kind, two arguments and result. The tree trailer is present
    /// even in the absence of a matching node.
    pub(in crate::tech) fn header(self) -> (Option<TechNodeId>, [i32; 4]) {
        use TechVisit::*;
        match self {
            Unlock { node, id } => (Some(node), [0, id.raw(), 0, 0]),
            ResearchAll { node, id, all_nodes } => (Some(node), [1, id.raw(), i32::from(all_nodes), 0]),
            ResearchKind { node, kind, epoch_only } => (Some(node), [2, kind as i32, i32::from(epoch_only), 0]),
            ObsoleteOutdated { node, epoch } => (Some(node), [3, epoch, 0, 0]),
            MakeObsolete { node, id, action } => (Some(node), [4, id.raw(), 0, action.map_or(0, |a| a as i32)]),
            SetObsolete { node, change } => {
                let header = match change {
                    ObsoleteChange::Cleared => [5, 0, 0, 4],
                    ObsoleteChange::AlreadySet => [5, 1, 0, 0],
                    ObsoleteChange::Set => [5, 1, 0, 1],
                };
                (Some(node), header)
            }
            SetEpoch { epoch, changed } => (None, [7, epoch, 0, i32::from(changed)]),
            AdvanceEpoch { next, end, advanced } => (None, [8, next, end, i32::from(advanced)]),
            SetAvailable { id, value, change } => {
                let (node, result) = match change {
                    AvailabilityChange::Missing => (None, 0),
                    AvailabilityChange::Set(n) => (Some(n), 1),
                    AvailabilityChange::Delayed(n) => (Some(n), 2),
                };
                (node, [9, id.raw(), i32::from(value), result])
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn absent_delayed_and_changed_nodes_keep_their_tnwk_trailers() {
        let node = crate::tech::store::TechStore::default().new_node(false);
        let id = TechnologyId::new(1005);
        for (change, expected, code) in [
            (AvailabilityChange::Missing, None, 0),
            (AvailabilityChange::Set(node), Some(node), 1),
            (AvailabilityChange::Delayed(node), Some(node), 2),
        ] {
            for value in [false, true] {
                let visit = TechVisit::SetAvailable { id, value, change };
                assert_eq!(visit.header(), (expected, [9, 1005, i32::from(value), code]));
            }
        }
    }

    #[test]
    fn clearing_a_node_and_skipping_an_obsolete_epoch_have_distinct_results() {
        let node = crate::tech::store::TechStore::default().new_node(true);
        let id = TechnologyId::new(1);
        for (action, code) in [
            (None, 0),
            (Some(EeTechMakeObsolete::Node), 1),
            (Some(EeTechMakeObsolete::Epoch), 2),
            (Some(EeTechMakeObsolete::Nothing), 3),
        ] {
            let visit = TechVisit::MakeObsolete { node, id, action };
            assert_eq!(visit.header(), (Some(node), [4, 1, 0, code]));
        }
        for (change, flag, code) in
            [(ObsoleteChange::Cleared, 0, 4), (ObsoleteChange::AlreadySet, 1, 0), (ObsoleteChange::Set, 1, 1)]
        {
            let visit = TechVisit::SetObsolete { node, change };
            assert_eq!(visit.header(), (Some(node), [5, flag, 0, code]));
        }
    }
}
