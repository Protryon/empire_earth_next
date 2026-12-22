use super::*;

#[test]
fn the_signals_are_read_and_written_in_place() {
    let m = MouseSignals::new(8, 1.0);
    let bounds = GeRectangle { bottom: 100.0, left: 0.0, right: 200.0, top: 0.0 };
    m.set_bounds(bounds, true);
    m.set_position(Ge2DPoint { x: 5.0, y: 6.0 });
    m.set_pointer(3);
    assert_eq!(m.position(), Ge2DPoint { x: 5.0, y: 6.0 });
    assert_eq!((m.pointer(), m.overlay(), m.frozen(), m.sensitivity()), (3, 8, false, 1.0));
    std::thread::scope(|s| {
        s.spawn(|| {
            m.set_sensitivity(0.75);
            m.set_position(Ge2DPoint { x: 84.0, y: 7.0 });
            m.set_pointer(4);
            m.set_shift_mode(true);
            m.set_frozen(true);
        });
    });
    assert!(m.shift_mode());
    assert_eq!(m.sensitivity(), 0.75);
    assert_eq!(m.pointer_state(), ([84.0, 7.0], 4, 8, true));
    m.set_wheel(-120);
    assert_eq!(m.wheel(), -120);
    assert!(m.frozen());
    // a position is clamped to the bounds
    m.set_position(Ge2DPoint { x: 250.0, y: -3.0 });
    assert_eq!(m.position(), mouse::clamp_position(Ge2DPoint { x: 250.0, y: -3.0 }, &bounds));
    // a restored one is not, nor is it by bounds set without the clamp
    m.restore_position(Ge2DPoint { x: -4.0, y: 35.0 });
    assert_eq!(m.position().x, -4.0);
    m.set_bounds(bounds, false);
    assert_eq!(m.position().x, -4.0);
    m.set_bounds(bounds, true);
    assert_eq!(m.position().x, 0.0);
}
