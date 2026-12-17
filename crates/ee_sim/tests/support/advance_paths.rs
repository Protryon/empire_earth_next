use ee_sim::{astar::pm, world::game_hooks::WorldStore};

/// Advance one due path pass, including its reentrant repair boundaries.
pub fn at(store: &WorldStore, now: i32) {
    store.update(|world| {
        world.install_legacy_physics(ee_sim::units::physics_save::EeUnitsPhysicsSaved {
            mGameTime: now,
            ..world.shared.clock.saved()
        })
    });
    let mut tick = pm::PathUpdate::begin(store).unwrap();
    while let Some(mut edit) = tick.run() {
        while let Some(output) = store.update(|world| edit.advance(world)) {
            let Some(repair) = output.commit() else { break };
            edit = pm::PathMutation::Repair(repair);
        }
    }
}
