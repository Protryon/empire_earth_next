use super::*;

// one test: the registrations are process-wide
#[test]
fn the_registered_mouse_is_read_and_written_in_place() {
    unregister_mouse();
    assert_eq!(mouse_position(), None);
    let m = Arc::new(MouseSignals::new(8, 1.0));
    let bounds = GeRectangle { bottom: 100.0, left: 0.0, right: 200.0, top: 0.0 };
    m.set_bounds(bounds, true);
    m.set_position(Ge2DPoint { x: 5.0, y: 6.0 });
    m.set_pointer(3);
    register_mouse(m.clone());
    assert_eq!(with_mouse(|_| MOUSE.try_lock().is_err()), Some(true));
    assert_eq!(mouse_position(), Some(Ge2DPoint { x: 5.0, y: 6.0 }));
    assert_eq!(
        (mouse_pointer(), mouse_overlay(), mouse_frozen(), mouse_sensitivity()),
        (Some(3), Some(8), Some(false), Some(1.0))
    );
    std::thread::spawn(|| {
        set_mouse_sensitivity(0.75);
        set_mouse_position(Ge2DPoint { x: 84.0, y: 7.0 });
        set_mouse_pointer(4);
        set_mouse_shift_mode(true);
        set_mouse_frozen(true);
    })
    .join()
    .unwrap();
    assert!(m.shift_mode());
    assert_eq!(m.sensitivity(), 0.75);
    assert_eq!(pointer_state(), Some(([84.0, 7.0], 4, 8, true)));
    m.set_wheel(-120);
    assert_eq!(mouse_wheel(), Some(-120));
    assert_eq!(mouse_frozen(), Some(true));
    set_mouse_position(Ge2DPoint { x: 250.0, y: -3.0 });
    let (pointer, position) = (m.pointer(), m.position());
    assert_eq!(pointer, 4);
    assert_eq!(position, mouse::clamp_position(Ge2DPoint { x: 250.0, y: -3.0 }, &bounds));
    unregister_mouse();
    let retired = m;
    set_mouse_pointer(9);
    set_mouse_frozen(false);
    set_mouse_shift_mode(false);
    assert_eq!(mouse_pointer(), None);
    assert_eq!(mouse_frozen(), None);
    assert_eq!(retired.pointer(), 4);
    assert!(retired.frozen() && retired.shift_mode());
    assert_eq!(mouse_wheel(), None);
    let next = Arc::new(MouseSignals::default());
    let weak = Arc::downgrade(&next);
    register_mouse(next);
    restore_mouse_position(Ge2DPoint { x: -4.0, y: 35.0 });
    assert_eq!(mouse_position().unwrap().x, -4.0);
    set_mouse_bounds(bounds, false);
    assert_eq!(mouse_position().unwrap().x, -4.0);
    set_mouse_bounds(bounds, true);
    assert_eq!(mouse_position().unwrap().x, 0.0);
    assert_eq!(retired.position(), position);
    unregister_mouse();
    assert!(weak.upgrade().is_none());
}
