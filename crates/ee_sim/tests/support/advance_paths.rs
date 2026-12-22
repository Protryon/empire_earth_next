use ee_sim::{astar::pm, world::game_hooks::WorldStore};

/// Advance one due path pass, including its reentrant repair boundaries.
pub fn at(store: &WorldStore, now: i32) {
    store.update(|world| {
        world.install_legacy_physics(ee_sim::units::physics_save::EeUnitsPhysicsSaved {
            mGameTime: now,
            ..world.shared.clock.saved()
        })
    });
    let mut tick = store.update(|sim_world| pm::PathUpdate::begin(store, sim_world).unwrap());
    while let Some(mut edit) = store.update(|sim_world| tick.run(sim_world)) {
        while let Some(output) = store.update(|world| edit.advance(world)) {
            let Some(repair) = output.commit() else { break };
            edit = pm::PathMutation::Repair(repair);
        }
    }
}
