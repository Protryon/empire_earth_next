use ee_sim::units::physics_save::SessionClock;

#[test]
fn offline_cinematic_rate_survives_a_save_and_restore_at_fractional_speed() {
    let clock = SessionClock::default();
    let mut restored = ee_sim::World::new();
    for rate in [2, 16, 30] {
        for n in 0..24 {
            let speed = n as f32 * 0.1 + 0.1;
            clock.set_rate(rate, speed);
            restored.install_legacy_physics(clock.saved());
            let base = restored.shared.clock.restored_tick_rate(speed);
            assert_eq!(base, rate);
            restored.shared.clock.set_rate(base, 1.0);
            assert_eq!(restored.shared.clock.saved().mTickSeconds, 1.0 / rate as f32);
        }
    }
}
