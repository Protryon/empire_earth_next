//! The Sound Engine's instance nodes (`SESMInstanceNode`): a played sound as the game holds it, pooled and reference
//! counted. Units, unit classes and effects hold them, in their records as raw numbers, so a [`Node`] is a slot of the
//! engine's one [`NodePool`] (1-based, never 0); a handle whose node is gone reads as `None` and changes nothing. Raw
//! numbers go through [`node_reference`] and [`node_dereference`].
//!
//! And the scores (`SEScore`): a music segment, owned by whoever holds the [`Score`].

use crate::sound::engine::engine;
use crate::sound::manager::{Node, NodeFields, Place, NONE};
use crate::sound::sys;

/// An instance node: its reference count (0: free) and fields.
struct NodeSlot {
    refs: u32,
    fields: NodeFields,
}

/// A new node's fields (and a missing node's, for the manager's bookkeeping).
pub(crate) const CLEARED: NodeFields = NodeFields {
    category: NONE,
    sample_id: NONE,
    max_instances: 0,
    instance_id: NONE,
    instance_index: None,
    place: Place::Off,
    sample: None,
    volume: 0.0,
    pan: 0.0,
    pitch: 0.0,
};

/// The nodes made and not yet freed, and which of them are free to use again.
#[derive(Default)]
pub(crate) struct NodePool {
    slots: Vec<Option<NodeSlot>>,
    /// Their handles; the last one freed goes first.
    free: Vec<Node>,
}

impl NodePool {
    /// `GetNewSoundInstance`: a cleared node with one reference.
    fn take(&mut self) -> Node {
        let slot = NodeSlot { refs: 1, fields: CLEARED };
        let index = match self.free.pop() {
            Some(node) => node.0 - 1,
            None => self.slots.iter().position(Option::is_none).unwrap_or(self.slots.len()),
        };
        if index == self.slots.len() {
            self.slots.push(Some(slot));
        } else {
            self.slots[index] = Some(slot);
        }
        Node(index + 1)
    }

    fn get(&self, node: Node) -> Option<&NodeSlot> {
        self.slots.get(node.0.checked_sub(1)?)?.as_ref()
    }

    fn get_mut(&mut self, node: Node) -> Option<&mut NodeSlot> {
        self.slots.get_mut(node.0.checked_sub(1)?)?.as_mut()
    }

    /// One reference fewer: whether it was the last, which frees the node (it keeps its fields until taken again).
    fn dereference(&mut self, node: Node) -> bool {
        match self.get_mut(node) {
            // (one reference too many given back: a free node must not get into the pool twice)
            None | Some(NodeSlot { refs: 0, .. }) => false,
            Some(slot) => {
                slot.refs -= 1;
                let last = slot.refs == 0;
                if last {
                    self.free.push(node);
                }
                last
            }
        }
    }

    /// Drops the free nodes; the ones the game still holds stay.
    fn release_free(&mut self) {
        for node in std::mem::take(&mut self.free) {
            self.slots[node.0 - 1] = None;
        }
    }
}

/// `GetNewSoundInstance`.
pub(crate) fn node_new() -> Node {
    #[cfg(test)]
    sys::pool_used();
    engine().nodes.lock().take()
}

impl Node {
    /// The node's fields (None: no such node).
    pub fn fields(self) -> Option<NodeFields> {
        engine().nodes.lock().get(self).map(|s| s.fields)
    }

    pub(crate) fn set_fields(self, fields: NodeFields) {
        if let Some(slot) = engine().nodes.lock().get_mut(self) {
            slot.fields = fields;
        }
    }

    /// `SESMInstanceNode::Reference`.
    pub fn reference(self) {
        if let Some(slot) = engine().nodes.lock().get_mut(self) {
            slot.refs = slot.refs.wrapping_add(1);
        }
    }

    /// `SESMInstanceNode::Dereference`: the last reference returns the node to the pool.
    pub fn dereference(self) {
        let _last = engine().nodes.lock().dereference(self);
        #[cfg(test)]
        if _last {
            sys::pool_used();
        }
    }
}

/// [`Node::reference`] of a node a game record holds as a raw value (0: none, nothing).
pub fn node_reference(raw: usize) {
    if let Some(node) = Node::from_raw(raw) {
        node.reference();
    }
}

/// [`Node::dereference`] of a node a game record holds as a raw value (0: none, nothing).
pub fn node_dereference(raw: usize) {
    if let Some(node) = Node::from_raw(raw) {
        node.dereference();
    }
}

/// `SESoundManager::CleanupMemoryPoolAndDestroyCriticalSections`: frees the free nodes.
pub fn pool_cleanup() {
    engine().nodes.lock().release_free();
}

/// A score: its music segment. A clone is the same score.
#[derive(Clone, PartialEq)]
pub struct Score {
    segment: sys::Segment,
}

impl Score {
    pub(crate) fn new(segment: sys::Segment) -> Score {
        Score { segment }
    }

    pub(crate) fn segment(&self) -> &sys::Segment {
        &self.segment
    }

    /// `delete score`: releases its segment.
    pub(crate) fn delete(self) {
        self.segment.release();
    }

    /// `SEScore::GetRepeatCount`.
    pub fn repeat_count(&self) -> u32 {
        self.segment.repeats()
    }

    /// `SEScore::SetRepeatCount` (the game loops a score with a large count).
    pub fn set_repeat_count(&self, count: u32) {
        self.segment.set_repeats(count);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_node_goes_back_to_the_pool_with_its_last_reference() {
        let mut pool = NodePool::default();
        let (a, b) = (pool.take(), pool.take());
        assert_eq!((a, b), (Node(1), Node(2)));
        pool.get_mut(a).unwrap().refs += 1;
        pool.get_mut(a).unwrap().fields.volume = 0.5;
        assert!(!pool.dereference(a));
        assert!(pool.dereference(a));
        assert!(!pool.dereference(a), "free already");
        assert_eq!(pool.take(), a, "the freed node goes first");
        assert_eq!(pool.get(a).map(|s| (s.refs, s.fields)), Some((1, CLEARED)));

        // a cleanup frees what is free and keeps what the game holds
        assert!(pool.dereference(a));
        pool.release_free();
        assert!(pool.get(a).is_none() && pool.get(b).is_some());
        assert!(!pool.dereference(a), "gone: nothing");
        assert_eq!(pool.take(), a, "a freed slot is used again");
        assert_eq!(pool.take(), Node(3));
    }

    #[test]
    fn a_missing_node_reads_as_none() {
        // never made in this process: the pool cannot hold it
        let node = Node(usize::MAX);
        assert_eq!(node.fields(), None);
        node.reference();
        node.dereference();
        node_reference(0);
        node_dereference(0);
    }
}
