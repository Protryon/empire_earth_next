//! The tech tree's views over nodes in the world's tech store.

use super::*;
use crate::tech::nodes::{EeTechNodeDataFields, EeTechNodeFields};

/// A fake player whose `mTechnologies` is `tree` and whose computer-player fields are `cp`.
fn fake_player(tree: Option<TechTreeId>, cp: EeCpFields) -> Box<crate::world::player::Player> {
    let mut player = Box::new(crate::world::player::Player::new_computer());
    player.objects.mTechnologies = tree;
    player.computer_mut().unwrap().fields = cp;
    player
}

/// A node (or an epoch) in the store with its data and unit classes.
fn node(id: i32, epoch: i32, classes: &[u32], is_epoch: bool) -> TechNodeId {
    let mut d = EeTechNodeDataFields { mID: id, mDefaultUnitClass: 0x20, mKind: 4, ..Default::default() };
    d.mCosts[2] = 150;
    let f = EeTechNodeFields {
        mEpoch: epoch,
        mObsoleteEpoch: 14,
        mIsResearched: id == 1001,
        mRequiredSOL: 7,
        mCurrentSOL: 3,
        ..Default::default()
    };
    let n = store::test_node(f, Some(d), is_epoch);
    store::with_mut(|s| s.node_data_mut(n).unwrap().classes.classes = classes.to_vec());
    n
}

#[test]
fn tree_and_nodes() {
    let e0 = node(0, 0, &[], true);
    let e1 = node(1, 1, &[], true);
    let a = node(1000, 1, &[0x20, 0x41], false);
    let b = node(1001, 1, &[], false);
    let c = node(1002, 1, &[0x99], false);
    store::with_mut(|s| {
        let l = s.lists_mut(e1).unwrap();
        l.nodes.extend([(1000, a), (1001, b), (1002, c)]);
    });
    let tree = store::new_tree();
    store::with_tree_mut(tree, |tf| {
        tf.mCurrentEpoch = 1;
        tf.epochs_mut().extend([e0, e1]);
    });
    let cp = EeCpFields { mDifficulty: 2, ..Default::default() };
    let player = fake_player(Some(tree), cp);
    RecordRead::scope(|t| {
        let p = PlayerView::of(t, &*player as *const crate::world::player::Player as u64).unwrap();
        let cpf = p.computer_fields();
        assert_eq!(cpf.get().mDifficulty, 2);
        let tv = p.tech_tree().unwrap();
        assert!(tv.node(1000).is_none());
        for id in 1000..=1002 {
            crate::tech::store::with_mut(|s| s.register_node_epoch(id, 1));
        }
        assert!(tv.epoch(-1).is_none());
        assert_eq!(tv.current_epoch(), 1);
        assert_eq!(tv.epochs(), 2);
        assert!(tv.epoch(2).is_none());
        assert_eq!(tv.epoch(1).unwrap().id(), 1);
        let mut ids = Vec::new();
        tv.epoch_node_ids(0, &mut ids);
        assert!(ids.is_empty());
        tv.epoch_node_ids(1, &mut ids);
        assert_eq!(ids, vec![1000, 1001, 1002]);
        let n = tv.node(1000).unwrap();
        assert_eq!((n.id(), n.epoch(), n.obsolete_epoch(), n.researched()), (1000, 1, 14, false));
        assert_eq!((n.unit_classes_len(), n.unit_class(0), n.unit_class(1), n.unit_class(2)), (2, 0x20, 0x41, 0x20));
        assert!(n.contains_class(0x41) && !n.contains_class(0x99));
        assert_eq!(n.data().unwrap().mCosts[2], 150);
        assert_eq!(NodeView::of(t, n.handle()).map(|v| v.node_id()), Some(a));
        assert!(tv.node(1001).unwrap().researched());
        assert!(tv.node(5000).is_none());
        let e = tv.epoch(1).unwrap();
        assert_eq!((e.required_sol(), e.current_sol(), e.unit_classes_len()), (7, 3, 0));
        n.update(|f| f.mIsResearched = true);
        assert!(tv.node(1000).unwrap().researched());
    });
}

#[test]
fn no_tree_no_data() {
    let player = fake_player(None, EeCpFields::default());
    RecordRead::scope(|t| {
        let p = PlayerView::of(t, &*player as *const crate::world::player::Player as u64).unwrap();
        assert!(p.tech_tree().is_none());
        let bare = store::test_node(EeTechNodeFields::default(), None, false);
        let n = NodeView::of_id(t, bare);
        assert!(n.data().is_none());
        assert_eq!((n.id(), n.unit_classes_len(), n.unit_class(0)), (-1, 0, 0));
        assert!(NodeView::of(t, 0).is_none());
    });
}
