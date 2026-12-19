//! Driver streams use the same native descriptors as the batch log.
pub use ee_game_platform::stdio::SavedStderr;
#[cfg(not(test))]
pub use ee_game_platform::stdio::{quit, write};

#[cfg(test)]
pub fn write(_: i32, _: &[u8], _: bool) {}
#[cfg(test)]
pub fn quit(code: i32) -> ! {
    std::process::exit(code)
}

#[cfg(test)]
mod tests {
    #[test]
    fn rng_trace_records_the_settings() {
        let path = std::env::temp_dir().join(format!("ee-rng-trace-{}.txt", std::process::id()));
        let _ = std::fs::remove_file(&path);
        use ee_sim::units::physics_save::EeUnitsPhysicsSaved;
        let mut world = ee_sim::World::new();
        let game = world.shared.clone();
        let other = ee_sim::world::game_hooks::SharedWorld::default();
        game.trace_draws(path.clone(), 600);
        world.publish_clock();
        world.install_legacy_physics(EeUnitsPhysicsSaved { mGameTime: 600, ..Default::default() });
        game.random.generate();
        assert!(!path.exists());
        world.install_legacy_physics(EeUnitsPhysicsSaved { mGameTime: 601, ..Default::default() });
        other.random.generate();
        assert!(!path.exists());
        let trace = game.random.trace_units().unwrap();
        trace.set_unit(15);
        game.random.generate();
        let recorded_seed = game.random.seed();
        world.retire_clock();
        game.random.generate();
        drop(trace);
        game.random.set_draw_trace(None);
        let text = std::fs::read_to_string(&path).unwrap();
        std::fs::remove_file(path).unwrap();
        assert_eq!(text.lines().count(), 1);
        assert!(text.starts_with(&format!("1 {recorded_seed:08x} 601 u=15")));
    }
}
