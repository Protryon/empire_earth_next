//! Technology sweep orchestration and civilization capture records. The
//! simulation owns the TSWP node walk and recursive technology pricing.

use ee_base::error::checksum::EeErrorChecksum;
use ee_sim::tech::capture_rec::capture_tree;
use ee_sim::tech::sweep::Sweep;

use super::P;
use crate::tech_tree::load::TbRecord;
use crate::tech_tree::objects as ob;

/// The tree's bytes (EETechCaptureTree): its player index and epochs.
fn tree_bytes(r: &mut TbRecord, tree: P) {
    let player_index = crate::tech_tree::load::player_index(tree);
    let bytes = ob::with_tree(tree, |tf| capture_tree(tf, player_index));
    r.bytes(&bytes);
}

// Preserve holes in the class table. Only the prerequisite codes need to
// survive across the sweep's tech callbacks.
fn class_technologies(table: &ee_sim::world::unit_class::UnitClassTable) -> Vec<Option<i32>> {
    let mut classes = vec![None; table.len()];
    for (id, class) in table.iter() {
        classes[id.index()] = Some(class.fields.mTechnology as i32);
    }
    classes
}

/// TSWP (EETechCaptureSweep): per player (1 on) its tree's head record, then one record per node and epoch.
pub fn ee_gamecpp_tech_capture_sweep() {
    let players = crate::gamecpp::records::PublishedWorld::capture();
    let classes = ee_sim::world::unit_class::with_class_table(class_technologies);
    for p in 1..players.count {
        let player = players.at(p as i64);
        if player == 0 {
            continue;
        }
        let Some((mut sweep, tech_sum)) = ee_sim::tech::store::with(|_, world| Sweep::prepare(world, player, p as i32))
        else {
            continue;
        };
        // Verification may invoke the game error handler.
        let mut checksum = EeErrorChecksum::new(true);
        checksum.add(b"EETechTree", tech_sum.verified());
        sweep.write_header(checksum.total());
        for &id in sweep.ids() {
            ee_sim::tech::store::with(|_, world| sweep.write_node(world, id, &classes));
        }
    }
}

/// The player's tree's part of the civilization capture's CVAP (nothing without a tree): the tree's record, then its
/// node ids (GetNodeIDs) and each node's flags (researched, obsolete, available, allowed, 16 for a node; 0 for none).
pub(crate) fn tree_nodes_record(player: P) -> Vec<u8> {
    let mut r = TbRecord::default();
    let tree = ob::player_tree(player);
    if tree == 0 {
        return r.0;
    }
    tree_bytes(&mut r, tree);
    let ids = crate::tech_tree::host::node_ids(tree);
    r.u32(ids.len() as u32);
    for id in ids {
        r.i32(id as i32);
        let Some(node) = ob::get(tree, id as i32) else {
            r.u32(0);
            continue;
        };
        let f = ob::nf(node);
        r.u32(
            f.mIsResearched as u32
                | (f.mIsObsolete as u32) << 1
                | (f.mIsAvailable as u32) << 2
                | (f.mIsAllowed as u32) << 3
                | 16,
        );
    }
    r.0
}

/// The upgrade's record (EVAT, CVAP): its numeric block (mAreaEffectScale .. the conversion flags; no pointers), its
/// size first; 0 for no upgrade. mMediaCount and mButtonLoadCount count the presentation's media loads
/// (EEPlayer::LoadUnitClassMedia, SwapClassButtonMedia), which run when the loader gets to them: written as 0, so the
/// record carries simulation state only.
pub(crate) fn upgrade_record(u: P) -> Vec<u8> {
    if u == 0 {
        return 0u32.to_le_bytes().to_vec();
    }
    ee_sim::scenario::event::upgrade_bytes(crate::gamecpp::records::stats(u))
}

/// The player's record (EVAT, CVAP): the fields the effects change (population bonus, tribute fee, mBB44); -1 for no
/// player.
pub(crate) fn player_record(pl: P) -> Vec<u8> {
    let mut r = TbRecord::default();
    if pl == 0 {
        r.i32(-1);
    } else {
        // SAFETY: the live player's records
        let (rts, f) = (&*crate::gamecpp::records::pl_rts_mut(pl), &*crate::gamecpp::records::pl_fields_mut(pl));
        r.i32(rts.mPlayerID as i32);
        r.i32(f.mPopulationLimitBonus as i32);
        r.bytes(&f.mTributeFee.to_le_bytes());
        r.u32(f.mBB44 as u32);
    }
    r.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sweep_keeps_empty_class_slots_and_owns_the_snapshot() {
        let mut world = ee_sim::World::new();
        let id = ee_sim::ids::ClassId::new(2);
        let mut class = ee_sim::world::UnitClass::new();
        class.fields.mTechnology = 42;
        world.unit_classes_mut().insert(id, class);
        let codes = class_technologies(world.unit_classes());
        drop(world);
        assert_eq!(codes, [None, None, Some(42)]);
    }

    #[test]
    fn the_checksum_of_one_entry_is_its_value() {
        let mut c = EeErrorChecksum::new(true);
        c.add(b"EETechTree", 0xdead_beef);
        assert_eq!(c.total(), 0xdead_beef);
    }
}
