use ee_sim::scenario::{effect_bindings::ScenarioServices, entry::Offline};
use ee_sim::units::physics_save::SessionClock;

#[test]
fn offline_cinematic_rate_survives_a_save_and_restore_at_fractional_speed() {
    let clock = SessionClock::default();
    let restored = SessionClock::default();
    for rate in [2, 16, 30] {
        for n in 0..24 {
            let speed = n as f32 * 0.1 + 0.1;
            clock.set_rate(rate, speed);
            restored.update(|saved| *saved = clock.saved());
            let base = Offline::tick_rate(&restored, speed);
            assert_eq!(base, rate);
            restored.set_rate(base, 1.0);
            assert_eq!(restored.saved().mTickSeconds, 1.0 / rate as f32);
        }
    }
}
