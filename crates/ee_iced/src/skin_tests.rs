//! [`SkinnedButton`] on iced's CPU renderer (`iced_tiny_skia`: no device, the same pixels everywhere): clicks,
//! presses that end elsewhere, hover, the probe, and its pixels against the golden hashes in `snapshots/`
//! (written by the first run; a change is a deliberate re-baseline: delete the file, run, say why in the commit).

use super::*;
use crate::probe;
use iced_core::{Settings, Theme};
use iced_test::simulator::Simulator;

type Cpu = iced_tiny_skia::Renderer;

#[derive(Clone, Debug, PartialEq)]
enum Msg {
    Go,
    Hover(bool),
}

/// A 256 x 170 button texture as the game's: the normal frame rows 0..84 (red), the pressed frame 85..169 (blue), the
/// caps (columns 0..84 and 147..256) darker than the middle.
fn texture() -> Rgba {
    let (width, height) = (256u32, 170u32);
    let mut pixels = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        for x in 0..width {
            let (r, g, b) = if y < 85 { (200u8, 40u8, 40u8) } else { (40, 40, 200) };
            let k = if !(84..147).contains(&x) { 2 } else { 1 };
            pixels.extend_from_slice(&[r / k, g / k, b / k, 255]);
        }
    }
    Rgba { width, height, pixels, scale: 1 }
}

fn skin() -> ButtonSkin {
    let t = texture();
    ButtonSkin {
        normal: Slices::cut(&t, 84..147, 0..84),
        pressed: Slices::cut(&t, 84..147, 85..169),
        hovered: None,
        font: iced_core::Font::with_name("Fira Sans"),
        text_size: 20.0,
        text_color: Color::WHITE,
        focus_color: Color::from_rgb8(236, 201, 8),
    }
}

#[test]
fn raster_reuses_the_fitted_frame_and_keeps_pack_resolution() {
    let cache = raster::Frame::default();
    let sheet = texture();
    let slices = Slices::cut(&sheet, 84..147, 0..84);
    let widths = [84., 207., 109.];
    let original = cache.get(&slices, widths).unwrap();
    assert_eq!(original.id(), cache.get(&slices, widths).unwrap().id());
    let resized = cache.get(&slices, [84., 300., 109.]).unwrap();
    assert_ne!(original.id(), resized.id());
    let pack = Slices::cut(&sheet.upscale_nearest(4), 84..147, 0..84);
    let image::Handle::Rgba { width, height, .. } = cache.get(&pack, widths).unwrap() else { panic!("an RGBA frame") };
    assert_eq!((width, height), (400 * 4, 84 * 4));
}

#[test]
fn translucent_button_slices_meet_without_gaps_or_overdraw() {
    let mut sheet = texture();
    for pixel in sheet.pixels.as_chunks_mut::<4>().0 {
        pixel[3] = 128;
    }
    let normal = Slices::cut(&sheet, 84..147, 0..84);
    let pressed = Slices::cut(&sheet, 84..147, 85..169);
    let state = State::default();
    // The main menu's first button at design size, widescreen, fractional DPI and portrait.
    // The same state survives pressing the button and resizing the window.
    for (x, width, height, scale) in
        [(312., 400., 84., 1.), (390., 500., 87.5, 1.), (415.9, 533.2, 83.9, 1.25), (119., 152., 92., 2.)]
    {
        let bounds = Rectangle { x, y: 2., width, height };
        let clip = Rectangle::with_size(Size::new(1024., 100.));
        let size = Size::new((clip.width * scale) as u32, (clip.height * scale) as u32);
        let viewport = iced_graphics::Viewport::with_physical_size(size, scale);
        let mut pixels = tiny_skia::Pixmap::new(size.width, size.height).unwrap();
        let mut mask = tiny_skia::Mask::new(size.width, size.height).unwrap();
        for (slices, is_pressed) in [(&normal, false), (&pressed, true), (&normal, false)] {
            let mut renderer = Cpu::new(iced_core::Font::DEFAULT, Pixels(16.));
            slices.draw(&mut renderer, bounds, clip, &state);
            renderer.draw(&mut pixels.as_mut(), &mut mask, &viewport, &[clip], Color::TRANSPARENT);
            let y = (bounds.center_y() * scale) as u32;
            let center = pixels.pixel((bounds.center_x() * scale) as u32, y).unwrap();
            assert!(center.red().max(center.blue()) > 75, "the brighter middle survives narrow layouts");
            for col in (x * scale).ceil() as u32..((x + width) * scale).floor() as u32 {
                let pixel = pixels.pixel(col, y).unwrap();
                assert_eq!(pixel.alpha(), 128, "column {col}, {bounds:?} at {scale}x");
                // The software renderer stores BGRA. A press switches red to blue.
                assert_eq!(pixel.red() > pixel.blue(), is_pressed);
            }
        }
    }
}

fn button(pressable: bool) -> SkinnedButton<'static, Msg> {
    let button = SkinnedButton::new(skin(), "go", "Go").on_hover(Msg::Hover);
    if pressable {
        button.on_press(Msg::Go)
    } else {
        button
    }
}

const SIZE: Size = Size::new(200.0, 60.0);
const INSIDE: Point = Point::new(100.0, 30.0);
const OUTSIDE: Point = Point::new(100.0, 200.0);

fn simulator(button: SkinnedButton<'static, Msg>) -> Simulator<'static, Msg, Theme, Cpu> {
    Simulator::with_size(Settings::default(), SIZE, button)
}

fn mouse_event(event: mouse::Event) -> Event {
    Event::Mouse(event)
}

fn press() -> Event {
    mouse_event(mouse::Event::ButtonPressed(mouse::Button::Left))
}

fn release() -> Event {
    mouse_event(mouse::Event::ButtonReleased(mouse::Button::Left))
}

fn moved(position: Point) -> Event {
    mouse_event(mouse::Event::CursorMoved { position })
}

fn messages(ui: Simulator<'static, Msg, Theme, Cpu>) -> Vec<Msg> {
    ui.into_messages().collect()
}

#[test]
fn a_click_on_the_label_presses() {
    let mut ui = simulator(button(true));
    ui.click("Go").expect("the button is found by its label");
    assert_eq!(messages(ui), vec![Msg::Hover(true), Msg::Go]);
}

#[test]
fn a_press_released_elsewhere_does_not_press() {
    let mut ui = simulator(button(true));
    ui.point_at(INSIDE);
    ui.simulate([press()]);
    ui.point_at(OUTSIDE);
    ui.simulate([moved(OUTSIDE), release()]);
    assert_eq!(messages(ui), vec![Msg::Hover(true), Msg::Hover(false)]);
}

#[test]
fn a_press_from_elsewhere_released_on_it_does_not_press() {
    let mut ui = simulator(button(true));
    ui.point_at(OUTSIDE);
    ui.simulate([press()]);
    ui.point_at(INSIDE);
    ui.simulate([moved(INSIDE), release()]);
    assert_eq!(messages(ui), vec![Msg::Hover(true)]);
}

#[test]
fn the_right_button_does_not_press() {
    let mut ui = simulator(button(true));
    ui.point_at(INSIDE);
    ui.simulate([
        mouse_event(mouse::Event::ButtonPressed(mouse::Button::Right)),
        mouse_event(mouse::Event::ButtonReleased(mouse::Button::Right)),
    ]);
    assert_eq!(messages(ui), vec![Msg::Hover(true)]);
}

#[test]
fn a_button_without_a_message_only_hovers() {
    let mut ui = simulator(button(false));
    ui.click("Go").expect("the button is found by its label");
    assert_eq!(messages(ui), vec![Msg::Hover(true)]);
}

#[test]
fn hover_comes_and_goes_once_each() {
    let mut ui = simulator(button(true));
    for position in [INSIDE, Point::new(110.0, 31.0), OUTSIDE, Point::new(0.0, 300.0)] {
        ui.point_at(position);
        ui.simulate([moved(position)]);
    }
    assert_eq!(messages(ui), vec![Msg::Hover(true), Msg::Hover(false)]);
}

#[test]
fn the_probe_lists_its_key_label_and_bounds() {
    let mut renderer = Cpu::new(iced_core::Font::with_name("Fira Sans"), Pixels(16.0));
    let found = probe::probe(button(true).into(), SIZE, &mut renderer);
    assert_eq!(found, vec![probe::Probed { key: "go", label: "Go".into(), bounds: Rectangle::with_size(SIZE) }]);
}

#[test]
fn the_slices_scale_the_caps_with_the_height() {
    let s = skin().normal;
    assert_eq!((s.left_width, s.right_width, s.height), (84.0, 109.0, 84.0));
}

/// The snapshot `name` against its golden hash in `snapshots/`.
fn check(ui: &mut Simulator<'_, Msg, Theme, Cpu>, name: &str) -> String {
    crate::golden::check(ui, name)
}

#[test]
fn pixels_plain_hovered_pressed() {
    let mut ui = simulator(button(true));
    let plain = check(&mut ui, "skinned_button_plain");
    ui.point_at(INSIDE);
    ui.simulate([moved(INSIDE)]);
    let hovered = check(&mut ui, "skinned_button_hovered");
    ui.simulate([press()]);
    let pressed = check(&mut ui, "skinned_button_pressed");
    // three different pictures: the label's colour, then the pressed frame
    assert!(plain != hovered && hovered != pressed && plain != pressed);
}

fn key_press(named: keyboard::key::Named) -> Event {
    Event::Keyboard(keyboard::Event::KeyPressed {
        key: keyboard::Key::Named(named),
        modified_key: keyboard::Key::Named(named),
        physical_key: keyboard::key::Physical::Unidentified(keyboard::key::NativeCode::Unidentified),
        location: keyboard::Location::Standard,
        modifiers: keyboard::Modifiers::empty(),
        text: None,
        repeat: false,
    })
}

#[test]
fn focused_button_activates_on_enter_and_space_and_draws_focus_ring() {
    // Unfocused ignores Enter and Space
    let mut unfocused = simulator(button(true));
    unfocused.simulate([key_press(keyboard::key::Named::Enter), key_press(keyboard::key::Named::Space)]);
    assert_eq!(messages(unfocused), vec![]);

    // Focused activates on Enter and Space
    let mut focused = simulator(button(true).focused(true));
    focused.simulate([key_press(keyboard::key::Named::Enter), key_press(keyboard::key::Named::Space)]);
    assert_eq!(messages(focused), vec![Msg::Go, Msg::Go]);

    // Focused visual snapshot differs from plain and hovered
    let mut plain_ui = simulator(button(true));
    let plain = check(&mut plain_ui, "skinned_button_plain");
    let mut focused_ui = simulator(button(true).focused(true));
    let focused_hash = check(&mut focused_ui, "skinned_button_focused");
    assert_ne!(plain, focused_hash);
}

#[test]
fn a_brightened_picture_lights_its_colour_and_keeps_its_alpha() {
    let picture = Rgba { width: 2, height: 1, pixels: vec![100, 50, 200, 128, 0, 10, 20, 255], scale: 2 };
    let lit = picture.brightened(1.5);
    assert_eq!(lit.pixels, vec![150, 75, 255, 128, 0, 15, 30, 255]);
    assert_eq!((lit.width, lit.height, lit.scale), (2, 1, 2));
}

#[test]
fn an_unlabelled_button_with_a_hover_frame_lights_up_under_the_pointer() {
    // the civilization builder's medallions: no label, so only a hover frame shows the pointer over them
    let t = texture();
    let skin = ButtonSkin { hovered: Some(Slices::cut(&t.brightened(1.5), 84..147, 0..84)), ..skin() };
    let make = || SkinnedButton::new(skin.clone(), "medallion", "").on_press(Msg::Go);
    let mut plain_ui = simulator(make());
    let plain = check(&mut plain_ui, "skinned_button_unlabelled_plain");
    let mut ui = simulator(make());
    ui.point_at(INSIDE);
    ui.simulate([moved(INSIDE)]);
    let hovered = check(&mut ui, "skinned_button_unlabelled_hovered");
    assert_ne!(plain, hovered, "the hover frame shows");
    // a button that cannot be pressed keeps its normal frame
    let mut idle = simulator(SkinnedButton::new(skin.clone(), "medallion", ""));
    idle.point_at(INSIDE);
    idle.simulate([moved(INSIDE)]);
    assert_eq!(check(&mut idle, "skinned_button_unlabelled_plain"), plain);
}
