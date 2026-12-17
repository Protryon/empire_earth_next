use ee_sim::World;

#[test]
fn offline_cinematic_rate_survives_a_save_and_restore_at_fractional_speed() {
    let mut source = World::new();
    let mut restored = World::new();
    for rate in [2, 16, 30] {
        for n in 0..24 {
            let speed = n as f32 * 0.1 + 0.1;
            source.set_physics_rate(rate, speed);
            restored.install_legacy_physics(source.shared.clock.saved());
            let base = restored.shared.clock.restored_tick_rate(speed);
            assert_eq!(base, rate);
            restored.set_physics_rate(base, 1.0);
            assert_eq!(restored.shared.clock.saved().mTickSeconds, 1.0 / rate as f32);
        }
    }
}
