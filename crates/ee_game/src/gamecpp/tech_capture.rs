//! Technology sweep orchestration. The
//! simulation owns the TSWP node walk and recursive technology pricing.

use ee_base::error::checksum::EeErrorChecksum;
use ee_sim::tech::sweep::Sweep;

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
    let mut classes = None;
    for p in 1..players.count {
        let player = players.at(p as i64);
        if player == 0 {
            continue;
        }
        let Some((mut sweep, tech_sum)) = ee_sim::tech::store::with(|_, world| {
            classes.get_or_insert_with(|| class_technologies(world.unit_classes()));
            Sweep::prepare(world, player, p as i32)
        }) else {
            continue;
        };
        let classes = classes.as_deref().expect("prepared classes");
        // Verification may invoke the game error handler.
        let mut checksum = EeErrorChecksum::new(true);
        checksum.add(b"EETechTree", tech_sum.verified());
        sweep.write_header(checksum.total());
        for &id in sweep.ids() {
            ee_sim::tech::store::with(|_, world| sweep.write_node(world, id, classes));
        }
    }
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
