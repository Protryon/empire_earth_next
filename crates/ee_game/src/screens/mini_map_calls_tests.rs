//! mini_map_calls.rs over the recording fake: each body's C++ calls, in the C++ order.

use super::*;
use crate::screens::game_cpp::Fake;

const MAP: usize = 0x90;

#[test]
fn construct_and_destroy() {
    let mut f = Fake::default();
    construct(&mut f, MAP, 5, 2);
    destroy(&mut f, MAP);
    assert_eq!(
        f.calls(),
        "mm_action_new(144)\nmm_rect_left(5)\nmm_rect_top(5)\nmm_set_origin(144, 2.0, 2.0)\n\
         mm_action(144)"
    );
}

#[test]
fn refreshes_world_before_copy() {
    let mut f = Fake::default();
    f.answer("mm_base_copy_data", &[3]);
    assert_eq!(copy_data(&mut f, MAP), 3);
    assert_eq!(f.calls(), "mm_update_world_texture()\nmm_base_copy_data(144)");
}

#[test]
fn the_presses_and_the_ops() {
    let mut f = Fake::default();
    f.answer("mm_window_width", &[800]).answer("mm_window_height", &[600]);
    assert_eq!(mouse_r_down(&mut f, MAP), 0);
    assert!(f.calls().ends_with(
        "mm_action_mode(144, 1)\nmm_action_point(144, 0.0, 0.0)\nmm_action_modifiers(144, 0)\nmm_post_action(144)\n\
         mm_capture(144)"
    ));
    let mut f = Fake::default();
    assert_eq!(rust_op(&mut f, MAP, EE_SCREENS_MM_OP_FLARE_DONE, 0, 0, None), Some(0));
    assert_eq!(rust_op(&mut f, MAP, EE_SCREENS_MM_OP_SEND_FLARE, 3, 4, None), Some(0));
    assert_eq!(rust_op(&mut f, MAP, EE_SCREENS_MM_OP_POINTER, 0, 0, None), Some(0));
    assert_eq!(rust_op(&mut f, MAP, EE_SCREENS_MM_OP_HAS_CAPTURE, 0, 0, None), Some(0));
    assert_eq!(
        f.calls(),
        "mm_pointer_clear()\nmm_form_ui_state_clear(144)\nmm_send_flare(3, 4)\nmm_pointer()\nmm_has_capture(144)"
    );
    let mut m = EeScreensMiniMapMouse::default();
    let mut f = Fake::default();
    f.answer("mm_form_mouse_x", &[0]).answer("mm_pixel_to_map", &[1, 2, 3, 4, 5, 6]);
    rust_op(&mut f, MAP, EE_SCREENS_MM_OP_READ_MOUSE, 0, 0, Some(&mut m));
    assert_eq!(m.pixel_to_map, [1.0, 2.0, 3.0, 4.0, 5.0, 6.0]);
    assert!(f.calls().ends_with("mm_pixel_to_map(1, 3)"));
}

#[test]
fn the_update() {
    let mut f = Fake::default();
    update_map(&mut f, 0);
    assert!(f.log.is_empty());
    update_map(&mut f, 5);
    let calls = f.calls();
    assert!(calls.starts_with("mm_map_width()\nmm_map_height()\nmm_map_size()\nmm_update_map_to_pixel(5, 0, 0)"));
    assert!(calls.contains("mm_set_bounds("));
    assert!(calls.ends_with("mm_set_transformation(5)"));
}

#[test]
fn set_location_keeps_the_origin_inside_the_border() {
    let mut f = Fake::default();
    f.answer("mm_border", &[2]);
    set_location(&mut f, MAP, 10.0, 20.0);
    assert_eq!(
        f.calls(),
        "mm_base_set_location(144, 10.0, 20.0)
mm_border(144)
mm_set_origin(144, 12.0, 22.0)"
    );
}

fn hud_event(button: ee_iced::MinimapButton) -> ee_iced::MinimapEvent {
    ee_iced::MinimapEvent { u: 0.25, v: 0.75, button, drag: false, shift: true, ctrl: true, alt: true }
}

#[test]
fn hud_uses_the_visible_map_size_and_captured_modifiers() {
    use ee_iced::MinimapButton;
    let mut f = Fake::default();
    f.answer("mm_window_width", &[1600, 1600])
        .answer("mm_window_height", &[1200, 1200])
        .answer("mm_bounds_edge", &[0, 0, 127, 127, 0, 0, 127, 127]);
    let size = (128.0 / 800.0, 128.0 / 600.0);
    let click = hud_event(MinimapButton::Right);
    assert_eq!(
        hud_target(&mut f, click, size, 2.0),
        Some(HudTarget::Queued(MinimapAction::Order { point: Ge2DPoint { x: 31.0, y: 95.0 }, modifiers: 7 }))
    );
    let drag = ee_iced::MinimapEvent { u: -0.5, v: 2.0, drag: true, ..hud_event(MinimapButton::Left) };
    assert_eq!(
        hud_target(&mut f, drag, size, 2.0),
        Some(HudTarget::Queued(MinimapAction::Camera(Ge2DPoint { x: 0.0, y: 127.0 })))
    );
    assert!(!f.calls().contains("mm_modifiers"));
    assert!(!f.calls().contains("mm_mouse"));
    assert_eq!(hud_target(&mut f, click, size, 0.0), None);
}

#[test]
fn hud_flare_uses_local_pixels_and_only_targets_valid_tiles() {
    let mut f = Fake::default();
    f.answer("mm_window_width", &[800; 3])
        .answer("mm_window_height", &[600; 3])
        .answer("mm_pointer", &[FLARE_POINTER; 3])
        .answer("mm_pixel_to_map", &[1, 0, 5, 0, 2, -3, 1, 0, 5, 0, 2, -3])
        .answer("mm_tile_exists", &[1, 0]);
    let click = hud_event(ee_iced::MinimapButton::Left);
    let size = (0.125, 0.125);
    assert_eq!(hud_target(&mut f, click, size, 1.0), Some(HudTarget::Flare { x: 30, y: 109 }));
    assert_eq!(hud_target(&mut f, click, size, 1.0), None);
    assert_eq!(hud_target(&mut f, ee_iced::MinimapEvent { drag: true, ..click }, size, 1.0), None);
    assert_eq!(f.calls().matches("mm_tile_exists(30, 109)").count(), 2);
}
