use super::*;

#[derive(Default)]
struct FakeMouse {
    position: Ge2DPoint,
    bounds: GeRectangle,
    wheel: i32,
    signals: Arc<MouseSignals>,
    overlay: i32,
    sensitivity: f32,
}

// one test: the registrations are process-wide
#[test]
fn the_registered_mouse_and_viewport_are_read_and_written_in_place() {
    // SAFETY: none registered
    unsafe {
        unregister_mouse();
        ee_gfx_main_viewport_set(std::ptr::null_mut());
    }
    assert_eq!(mouse_position(), None);
    assert!(main_viewport().is_none());
    let mut m = Box::new(FakeMouse {
        position: Ge2DPoint { x: 5.0, y: 6.0 },
        bounds: GeRectangle { bottom: 100.0, left: 0.0, right: 200.0, top: 0.0 },
        overlay: 8,
        sensitivity: 1.0,
        ..Default::default()
    });
    m.signals.set_pointer(3);
    let view = EeGfxMouseView {
        position: &mut m.position,
        bounds: &mut m.bounds,
        wheel: &mut m.wheel,
        signals: m.signals.clone(),
        overlay: &mut m.overlay,
        sensitivity: &mut m.sensitivity,
    };
    // SAFETY: the fake lives through the test
    unsafe { register_mouse(view) };
    assert_eq!(with_mouse(|_| MOUSE.try_lock().is_err()), Some(true));
    assert_eq!(mouse_position(), Some(Ge2DPoint { x: 5.0, y: 6.0 }));
    assert_eq!(
        (mouse_pointer(), mouse_overlay(), mouse_frozen(), mouse_sensitivity()),
        (Some(3), Some(8), Some(false), Some(1.0))
    );
    std::thread::spawn(|| {
        set_mouse_pointer(4);
        set_mouse_shift_mode(true);
        set_mouse_frozen(true);
    })
    .join()
    .unwrap();
    assert!(m.signals.shift_mode());
    assert_eq!(mouse_frozen(), Some(true));
    set_mouse_position(Ge2DPoint { x: 250.0, y: -3.0 });
    let (pointer, position) = (m.signals.pointer(), m.position);
    assert_eq!(pointer, 4);
    assert_eq!(position, mouse::clamp_position(Ge2DPoint { x: 250.0, y: -3.0 }, &m.bounds));
    let mut viewport = Box::new(crate::ge::viewport::GeViewport::default());
    viewport.view_rectangle.right = 1024.0;
    // SAFETY: the fake lives through the test
    unsafe { ee_gfx_main_viewport_set(&mut *viewport) };
    assert_eq!(main_viewport().map(|v| v.view_rectangle.right), Some(1024.0));
    // SAFETY: unregistered before the fakes go
    unsafe {
        unregister_mouse();
        ee_gfx_main_viewport_set(std::ptr::null_mut());
    }
    let retired = m.signals.clone();
    drop(m);
    set_mouse_pointer(9);
    set_mouse_frozen(false);
    set_mouse_shift_mode(false);
    assert_eq!(mouse_pointer(), None);
    assert_eq!(mouse_frozen(), None);
    assert_eq!(retired.pointer(), 4);
    assert!(retired.frozen() && retired.shift_mode());
    assert_eq!(mouse_wheel(), None);
}
