//! Technology sweep orchestration. The
//! simulation owns the TSWP node walk and recursive technology pricing.

use ee_base::error::checksum::ErrorChecksum;
use ee_sim::ids::TechnologyId;
use ee_sim::tech::sweep::Sweep;

// Preserve holes in the class table. Only the prerequisite codes need to
// survive across the sweep's tech callbacks.
fn class_technologies(table: &ee_sim::world::unit_class::UnitClassTable) -> Vec<Option<TechnologyId>> {
    let mut classes = vec![None; table.len()];
    for (id, class) in table.iter() {
        classes[id.index()] = class.fields.technology;
    }
    classes
}

/// TSWP (EETechCaptureSweep) over an explicit simulation owner and read token.
pub fn capture_sweep(
    _owner: &dyn ee_sim::world::game_hooks::GameWorld,
    token: &ee_sim::world::WorldRead,
    sim_world: &ee_sim::World,
) {
    let Some(view) = token.view_in(sim_world) else { return };
    let count = view.num_players() as usize;
    let mut classes = None;
    for p in 1..count {
        let Some(player) = view.player_key(p) else { continue };
        let Some((mut sweep, tech_sum)) = ({
            let world = sim_world;
            classes.get_or_insert_with(|| class_technologies(world.unit_classes()));
            Sweep::prepare(world, player, p as i32)
        }) else {
            continue;
        };
        let classes = classes.as_deref().expect("prepared classes");
        // Verification may invoke the game error handler.
        let mut checksum = ErrorChecksum::new(true);
        checksum.add(b"EETechTree", tech_sum.verified());
        sweep.write_header(checksum.total());
        for &id in sweep.ids() {
            sweep.write_node(sim_world, id, classes);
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
        class.fields.technology = Some(TechnologyId::new(42));
        world.unit_classes_mut().insert(id, class);
        let codes = class_technologies(world.unit_classes());
        drop(world);
        assert_eq!(codes, [None, None, Some(TechnologyId::new(42))]);
    }

    #[test]
    fn the_checksum_of_one_entry_is_its_value() {
        let mut c = ErrorChecksum::new(true);
        c.add(b"EETechTree", 0xdead_beef);
        assert_eq!(c.total(), 0xdead_beef);
    }
}
