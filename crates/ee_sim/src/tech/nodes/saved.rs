//! The tree in a saved game: its records, and the state applied after a load.

use super::*;

/// `kTechFirstNodeID`: the first id of a technology.
const FIRST_TECHNOLOGY: i32 = 1000;

/// `EETechTree::Load` from a saved game: the research lists for `ApplySavedState`, the epochs, each epoch's counter
/// (14 epochs before 0.234); every epoch up to the current one researched. The read status.
pub fn tree_load<H: TreeRecords + TechFile + ?Sized>(
    h: &mut H,
    _t: Tree,
    version: SaveVersion,
    sim_world: &mut crate::World,
) -> i32 {
    let mut num_epochs = 0;
    let mut num_ids = 0;
    let mut id = 0;
    let mut researched = false;
    let mut obsolete = false;
    let mut editor = false;
    tree_saved(h, |s| *s = EeTechTreeSaved::default(), sim_world);
    let mut result = h.read_long(&mut num_epochs, sim_world);
    if result != OK {
        return result;
    }
    let mut v = tree_view(h, sim_world).before_wonders;
    result = h.read_long(&mut v, sim_world);
    let slots = h.update_tree(
        |f| {
            f.epochs_before_wonders = v;
            if result == OK {
                f.is_loaded = true;
            }
            f.epochs().len() as i32
        },
        sim_world,
    );
    if result != OK {
        return result;
    }
    if num_epochs > slots {
        return ee_base::fs::Error::Failed.code();
    }
    result = h.read_long(&mut num_ids, sim_world);
    if result != OK {
        return result;
    }
    for _ in 0..num_ids.max(0) {
        result = h.read_long(&mut id, sim_world);
        if result == OK {
            result = h.read_bool(&mut researched, sim_world);
        }
        if result == OK {
            result = h.read_bool(&mut obsolete, sim_world);
        }
        if result != OK {
            return result;
        }
        let id = TechnologyId::new(id);
        if researched || obsolete {
            tree_saved(
                h,
                |s| {
                    if researched {
                        s.researched.push(id);
                    }
                    if obsolete {
                        s.obsolete.push(id);
                    }
                },
                sim_world,
            );
        }
        if h.read_bool(&mut editor, sim_world) == OK && editor {
            tree_saved(h, |s| s.editor_obsoleted.push(id), sim_world);
        }
    }
    // A short read still updates its destination. Each resumed edit
    // seeds the next field from the record left by the file callback.
    let mut current = h.tree_fields(|f| f.current_epoch, sim_world);
    result = h.read_long(&mut current, sim_world);
    let mut start = h.update_tree(
        |f| {
            f.current_epoch = current;
            f.start_epoch
        },
        sim_world,
    );
    if result == OK {
        result = h.read_long(&mut start, sim_world);
        let mut end = h.update_tree(
            |f| {
                f.start_epoch = start;
                f.end_epoch
            },
            sim_world,
        );
        if result == OK {
            result = h.read_long(&mut end, sim_world);
            h.update_tree(|f| f.end_epoch = end, sim_world);
        }
    }
    // Every epoch up to the current one is listed below. It is an epoch's id, and those lie before the technologies'.
    if result == OK && current >= FIRST_TECHNOLOGY {
        return ee_base::fs::Error::Failed.code();
    }

    // The counter section runs even after a failed range read. Its own
    // reads never replace the range result. Commit each counter before
    // selecting the next live epoch, including after a failed read.
    let epochs = if version < SaveVersion::minor(234) { 14 } else { num_epochs };
    let tree = h.tree().0;
    let mut previous = None;
    for index in 0..=epochs.max(0) {
        let next = h.write_store(
            |s| {
                if let Some((epoch, sol)) = previous.take() {
                    let f = s.fields_mut(epoch);
                    f.current_sol = sol;
                    f.is_counting_sol = false;
                    let id = s.node_data(epoch).expect("loaded epoch").fields.id;
                    s.tree_fields_mut(tree).saved.get_or_insert_with(Box::default).sols.push((id, sol));
                }
                if let Some(epoch) = s.tree_fields(tree).epoch(index.into()).filter(|_| index < epochs) {
                    return Some((epoch, s.fields(epoch).current_sol));
                }
                let fields = s.tree_fields_mut(tree);
                let saved = fields.saved.get_or_insert_with(Box::default);
                for e in (0..=fields.current_epoch).rev() {
                    saved.researched.insert(0, TechnologyId::of_epoch(e));
                }
                None
            },
            sim_world,
        );
        let Some((epoch, mut sol)) = next else { break };
        h.read_long(&mut sol, sim_world);
        previous = Some((epoch, sol));
    }
    result
}

/// `EETechTree::Save`: the researched (from the start epoch), obsolete or editor-obsoleted ids with their flags,
/// the epochs, each epoch's counter; the last epoch's write result.
pub fn tree_save<H: TreeRecords + TechFile + ?Sized>(h: &mut H, t: Tree, sim_world: &mut crate::World) -> i32 {
    let slots = h.epochs(sim_world);
    let mut result = h.write_long(slots, sim_world);
    if result == OK {
        result = h.write_long(tree_view(h, sim_world).before_wonders, sim_world);
        if result == OK {
            // Keep the ID list fixed, but release the borrow before verification
            // and read any remaining records after its callback returns.
            let mut selection = None;
            let mut kept = Vec::new();
            while !h.read_store(
                |s, _| {
                    let (start, ids) = selection.get_or_insert_with(|| {
                        (s.tree_fields(t.0).start_epoch, s.tree_ids(t.0).collect::<Vec<_>>().into_iter())
                    });
                    for id in ids {
                        let Some((researched, obsolete, editor)) = s.id_state(t.0, id) else { return false };
                        if obsolete || editor || (researched && s.epochs.epoch_of(id) >= *start) {
                            kept.push(id);
                        }
                    }
                    true
                },
                sim_world,
            ) {
                h.verify_failed(1319, sim_world);
            }
            result = h.write_long(kept.len() as i32, sim_world);
            if result == OK {
                for id in kept {
                    if result != OK {
                        break;
                    }
                    // File writes can re-enter the simulation. Emit the current
                    // flags for the selected ID, even if they changed since filtering.
                    let (researched, obsolete, editor) =
                        h.read_store(|s, _| s.id_state(t.0, id), sim_world).unwrap_or_default();
                    result = h.write_long(id.raw(), sim_world);
                    if result != OK {
                        continue;
                    }
                    result = h.write_bool(researched, sim_world);
                    if result != OK {
                        continue;
                    }
                    result = h.write_bool(obsolete, sim_world);
                    if result == OK {
                        result = h.write_bool(editor, sim_world);
                    }
                }
                if result == OK {
                    let v = tree_view(h, sim_world);
                    result = h.write_long(v.current, sim_world);
                    if result == OK {
                        result = h.write_long(v.start, sim_world);
                        if result == OK {
                            result = h.write_long(v.end, sim_world);
                        }
                    }
                }
            }
        }
    }
    for i in 0..slots {
        let sol = h.read_store(
            |s, _| {
                let e = s.tree_fields(t.0).epoch(i.into()).expect("an epoch on the list");
                s.fields(e).current_sol
            },
            sim_world,
        );
        result = h.write_long(sol, sim_world);
        if result != OK {
            h.verify_failed(1381, sim_world);
        }
    }
    result
}

/// `EETechTree::ApplySavedResearch`: the saved obsolete ids obsoleted (media kept), the researched ones made
/// available and researched.
pub fn tree_apply_saved_research<H: TechHost + ?Sized>(h: &mut H, _t: Tree, sim_world: &mut crate::World) {
    let tree = h.tree();
    // Freeze both lists together before the first event. Only keep IDs
    // across callbacks so each later lookup uses the current catalog.
    let mut obsolete = None;
    let mut researched = Vec::new();
    loop {
        let next = h.read_store(
            |s, _| {
                let ids = obsolete.get_or_insert_with(|| {
                    let Some(saved) = s.tree_fields(tree.0).saved.as_ref() else { return Vec::new().into_iter() };
                    researched = saved.researched.clone();
                    saved.obsolete.clone().into_iter()
                });
                ids.find_map(|id| s.tree_get(tree.0, id))
            },
            sim_world,
        );
        let Some(node) = next else { break };
        node_set_obsolete(h, node, true, sim_world);
        if obsolete.as_ref().is_some_and(|ids| ids.as_slice().is_empty()) {
            break;
        }
    }
    let mut ids = researched.into_iter();
    while !ids.as_slice().is_empty() {
        let ready = h.write_store(
            |s| {
                let node = ids.find_map(|id| s.tree_get(tree.0, id))?;
                s.fields_mut(node).is_available = true;
                Some(node)
            },
            sim_world,
        );
        let Some(node) = ready else { break };
        h.research_node(node, None, sim_world);
    }
}

impl store::TechStore {
    /// Both walks only modify editor flags. Resolve membership before
    /// changing any flags, then undo defaults in the original forward order.
    pub(super) fn restore_editor_flags(&mut self, tree: TechTreeId) {
        let listed = self.tree_fields(tree).saved.as_ref().map(|s| s.editor_obsoleted.clone()).unwrap_or_default();
        let cleared = self
            .node_ids(tree)
            .into_iter()
            .filter(|&id| {
                let Some(n) = self.tree_get(tree, id) else { return false };
                let d = &self.node_data(n).expect("loaded technology").fields;
                d.obsoleted_by_default && !listed.contains(&d.id)
            })
            .collect::<Vec<_>>();
        for (ids, value) in [(listed, true), (cleared, false)] {
            for id in ids {
                if let Some(n) = self.tree_get(tree, id) {
                    self.mark_editor_nodes(tree, n, value, true);
                }
            }
        }
    }
}

/// `EETechTree::ApplySavedState`: the editor flags, the epoch range, the research, each epoch's saved counter, then
/// every epoch's availability with its counting on, the interface.
pub fn tree_apply_saved_state<H: TechHost + ?Sized>(
    h: &mut H,
    t: Tree,
    apply_obsoleted: bool,
    apply_research: bool,
    sim_world: &mut crate::World,
) {
    let v = if apply_obsoleted {
        h.write_store(
            |s| {
                s.restore_editor_flags(t.0);
                TreeView::of(s.tree_fields(t.0))
            },
            sim_world,
        )
    } else {
        tree_view(h, sim_world)
    };
    tree_set_epoch_range(h, t, v.start, v.end, sim_world);
    if apply_research {
        tree_apply_saved_research(h, t, sim_world);
    }
    // Keep the count fixed but allow each availability callback to replace
    // subsequent entries. Enable counting before resolving the next slot.
    let mut count = None;
    let mut previous = None;
    let mut index = 0;
    while let Some(epoch) = h.commit_node(
        |s| {
            let count = *count.get_or_insert_with(|| s.restore_counters(t.0));
            if let Some(epoch) = previous {
                s.fields_mut(epoch).is_counting_sol = true;
            }
            if index >= count {
                return (None, NodeNotice::Refresh(TechRefresh::CurrentEpoch));
            }
            let epoch = s.tree_fields(t.0).epoch(i64::from(index)).expect("an epoch on the list");
            (Some(epoch), NodeNotice::None)
        },
        sim_world,
    ) {
        h.update_availability(epoch, sim_world);
        previous = Some(epoch);
        index += 1;
    }
}
