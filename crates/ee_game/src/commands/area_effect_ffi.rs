//! Simulation callbacks for area effects. Lists are selected by unit and kind.
//! Each entry is a retained handle into the effect store.
#![allow(clippy::unnecessary_cast)] // c_long and c_ulong are 32 bits on Windows, 64 on LP64

use crate::ui_host::game_cpp::AreaFfi;

/// Record the manager after the simulation completes its passes.
pub(crate) fn record_area_tick(
    world: &crate::sim_world::WorldCell,
    shared: &ee_sim::world::game_hooks::SharedWorld,
    elapsed: f32,
    sim_world: &ee_sim::World,
) {
    let mut host = AreaFfi { owner: Some(world) };
    let owner = &shared.recording;
    crate::commands::area_effect_capture::tick(
        world,
        &mut host,
        elapsed,
        owner.begin_area_tick(),
        &mut |tag, payload| owner.commit(tag, payload),
        sim_world,
    );
}
