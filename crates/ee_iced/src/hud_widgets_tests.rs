use super::*;
use iced_test::Simulator;

#[test]
fn sprite_button_emits_left_right_and_shift_clicks() {
    let size = Size::new(100.0, 40.0);
    let center = Point::new(50.0, 20.0);

    let build = || -> Element<'static, ButtonClick, iced_core::Theme, iced_tiny_skia::Renderer> {
        SpriteButton::new("btn").on_click(|c| c).into()
    };

    // Right-click
    let mut sim = Simulator::with_size(iced_core::Settings::default(), size, build());
    sim.point_at(center);
    sim.simulate([
        Event::Mouse(mouse::Event::CursorMoved { position: center }),
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)),
        Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Right)),
    ]);
    let clicks: Vec<_> = sim.into_messages().collect();
    assert_eq!(clicks, vec![ButtonClick { right_button: true, ..Default::default() }]);

    // Shift + left-click
    let mut sim = Simulator::with_size(iced_core::Settings::default(), size, build());
    sim.point_at(center);
    sim.simulate([
        Event::Keyboard(keyboard::Event::ModifiersChanged(keyboard::Modifiers::SHIFT)),
        Event::Mouse(mouse::Event::CursorMoved { position: center }),
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
        Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
    ]);
    let clicks: Vec<_> = sim.into_messages().collect();
    assert_eq!(clicks, vec![ButtonClick { shift: true, ..Default::default() }]);

    let mut sim = Simulator::with_size(iced_core::Settings::default(), size, build());
    sim.point_at(center);
    for _ in 0..2 {
        sim.simulate([
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
        ]);
    }
    let clicks: Vec<_> = sim.into_messages().collect();
    assert_eq!(clicks, vec![ButtonClick::default(), ButtonClick { double: true, ..Default::default() }]);
}

#[test]
fn fractional_tile_counts_have_no_transparent_columns_or_overdraw() {
    use iced_core::{Font, Pixels, Theme};
    use iced_tiny_skia::Renderer;
    // The top strip ends partway through its last repeat. At these
    // widths the 126-pixel source alternates between adjacent rounded spans.
    for (width, scale) in [(1024, 1.), (1280, 1.), (1024, 1.25)] {
        let handle = image::Handle::from_rgba(126, 35, [255u8, 255, 255, 128].repeat(126 * 35));
        let view: Element<'_, (), Theme, Renderer> =
            TiledSprite::tiled(handle, 12.6984, 1.).width(width as f32).height(22.).into();
        let mut renderer = Renderer::new(Font::DEFAULT, Pixels(16.));
        let size = Size::new(width as f32 + 40., 32.);
        let mut ui = iced_runtime::UserInterface::build(view, size, Default::default(), &mut renderer);
        ui.draw(&mut renderer, &Theme::Dark, &renderer::Style { text_color: Color::WHITE }, mouse::Cursor::Unavailable);
        let w = (size.width * scale) as u32;
        let h = (size.height * scale) as u32;
        let mut pixels = tiny_skia::Pixmap::new(w, h).unwrap();
        let mut mask = tiny_skia::Mask::new(w, h).unwrap();
        let viewport = iced_graphics::Viewport::with_physical_size(Size::new(w, h), scale);
        renderer.draw(&mut pixels.as_mut(), &mut mask, &viewport, &[Rectangle::with_size(size)], Color::BLACK);
        let inside = pixels.pixel(10, 12).unwrap().red();
        assert!(inside > 90);
        for x in 1..(width as f32 * scale) as u32 - 1 {
            let c = pixels.pixel(x, 12).unwrap().red();
            assert!(c.abs_diff(inside) <= 1, "strip {width} scale {scale}, column {x} is {c} instead of {inside}");
        }
        assert_eq!(pixels.pixel(w - 4, 12).unwrap().red(), 0);
    }
}

#[test]
fn flare_is_drawn_over_the_minimap_and_clipped_at_its_edge() {
    use iced_core::{Font, Pixels, Theme};
    use iced_tiny_skia::Renderer;
    let blue = image::Handle::from_rgba(32, 32, [0u8, 0, 255, 255].repeat(32 * 32));
    let ping = MinimapFlare {
        image: image::Handle::from_rgba(16, 16, [255u8, 0, 0, 255].repeat(16 * 16)),
        bounds: [0.75, 0.25, 0.5, 0.5],
    };
    let view: Element<'_, (), Theme, Renderer> =
        HudMinimap::new(Some(blue), [[0.0; 4]; 4], false).width(32.0).flare(Some(ping)).into();
    let mut renderer = Renderer::new(Font::DEFAULT, Pixels(16.0));
    let size = Size::new(48.0, 32.0);
    let mut ui = iced_runtime::UserInterface::build(view, size, Default::default(), &mut renderer);
    ui.draw(&mut renderer, &Theme::Dark, &renderer::Style { text_color: Color::WHITE }, mouse::Cursor::Unavailable);
    let mut pixels = tiny_skia::Pixmap::new(48, 32).unwrap();
    let mut mask = tiny_skia::Mask::new(48, 32).unwrap();
    let viewport = iced_graphics::Viewport::with_physical_size(Size::new(48, 32), 1.0);
    renderer.draw(&mut pixels.as_mut(), &mut mask, &viewport, &[Rectangle::with_size(size)], Color::WHITE);
    let rgb = |x| {
        let p = pixels.pixel(x, 16).unwrap();
        // iced_tiny_skia stores BGRA in its native window back buffer.
        [p.blue(), p.green(), p.red()]
    };
    assert_eq!(rgb(21), [0, 0, 255]);
    assert_eq!(rgb(28), [255, 0, 0]);
    assert_eq!(rgb(36), [255, 255, 255]);
}

#[test]
fn hud_minimap_emits_left_drag_and_right_events() {
    let size = Size::new(200.0, 100.0);
    let build = || -> Element<'static, MinimapEvent, iced_core::Theme, iced_tiny_skia::Renderer> {
        HudMinimap::new(None, [[0.0; 4]; 4], false).on_event(|e| e).into()
    };

    let p0 = Point::new(40.0, 50.0);
    let p1 = Point::new(160.0, 25.0);
    let mut sim = Simulator::with_size(iced_core::Settings::default(), size, build());
    sim.point_at(p0);
    sim.simulate([
        Event::Mouse(mouse::Event::CursorMoved { position: p0 }),
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
        Event::Mouse(mouse::Event::CursorMoved { position: p1 }),
        Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)),
    ]);
    let evs: Vec<_> = sim.into_messages().collect();
    assert_eq!(evs.len(), 3, "got {evs:?}");
    assert_eq!(evs[0].button, MinimapButton::Left);
    assert!(!evs[0].drag);
    assert!((evs[0].u - 0.2).abs() < 1e-4 && (evs[0].v - 0.5).abs() < 1e-4);
    assert_eq!(evs[1].button, MinimapButton::Left);
    assert!(evs[1].drag);
    assert!((evs[1].u - 0.8).abs() < 1e-4 && (evs[1].v - 0.25).abs() < 1e-4);
    assert_eq!(evs[2].button, MinimapButton::Right);
    assert!(!evs[2].drag);
}

#[test]
fn hud_unit_icon_bar_emits_slot_button_and_modifiers() {
    let size = Size::new(200.0, 40.0);
    let slots = vec![
        UnitIconSlot { icon: None, health: 1.0, marked: false, number: None },
        UnitIconSlot { icon: None, health: 0.7, marked: false, number: None },
        UnitIconSlot { icon: None, health: 0.3, marked: true, number: None },
    ];
    let build = || -> Element<'static, UnitIconClick, iced_core::Theme, iced_tiny_skia::Renderer> {
        HudUnitIconBar::new(slots.clone(), None, (40.0, 40.0), 1.0).on_click(|c| c).into()
    };

    // Slot 2 starts at x = 2 * (40 * 1.0 + 1) = 82.
    let p = Point::new(100.0, 20.0);
    let mut sim = Simulator::with_size(iced_core::Settings::default(), size, build());
    sim.point_at(p);
    sim.simulate([
        Event::Keyboard(keyboard::Event::ModifiersChanged(keyboard::Modifiers::SHIFT)),
        Event::Mouse(mouse::Event::CursorMoved { position: p }),
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
        Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
    ]);
    let clicks: Vec<_> = sim.into_messages().collect();
    assert_eq!(clicks, vec![UnitIconClick { slot: 2, right_button: false, shift: true, ctrl: false }]);
}

#[test]
fn subtract_rects_splits_around_covering_dialogs() {
    let base = Rectangle { x: 0.0, y: 560.0, width: 160.0, height: 20.0 };
    // Disjoint dialog leaves base untouched.
    let disjoint = Rectangle { x: 200.0, y: 50.0, width: 500.0, height: 400.0 };
    assert_eq!(subtract_rects(base, &[disjoint]), vec![base]);

    // Diplomacy dialog overlapping x >= 45 clips the right portion and preserves x = 0..45.
    let diplomacy = Rectangle { x: 45.0, y: 50.0, width: 936.0, height: 601.0 };
    assert_eq!(subtract_rects(base, &[diplomacy]), vec![Rectangle { x: 0.0, y: 560.0, width: 45.0, height: 20.0 }]);

    // Fully covered label (e.g. HP readout at x=88..170) yields no visible pieces.
    let hp_label = Rectangle { x: 88.0, y: 600.0, width: 82.0, height: 16.0 };
    assert!(subtract_rects(hp_label, &[diplomacy]).is_empty());
}

#[test]
fn clipped_label_hides_text_inside_excluded_rect() {
    crate::load_test_fonts();
    let font = iced_core::Font::with_name("Liberation Sans");

    let (w, h) = (120u32, 32u32);
    let size = Size::new(w as f32, h as f32);
    let exclude = Rectangle { x: 40.0, y: 0.0, width: 80.0, height: 32.0 };
    let widget = ClippedLabel::new("Ancient Greece", font, 16.0, Color::WHITE, text::Alignment::Left, vec![exclude]);
    let mut renderer = iced_tiny_skia::Renderer::new(font, Pixels(16.0));
    let element: Element<'_, (), iced_core::Theme, iced_tiny_skia::Renderer> = widget.into();
    let cache = iced_runtime::user_interface::Cache::default();
    let mut ui = iced_runtime::UserInterface::build(element, size, cache, &mut renderer);
    let style = renderer::Style { text_color: Color::WHITE };
    ui.draw(&mut renderer, &iced_core::Theme::Dark, &style, mouse::Cursor::Unavailable);
    let mut pixmap = tiny_skia::Pixmap::new(w, h).expect("pixmap");
    let mut mask = tiny_skia::Mask::new(w, h).expect("mask");
    let viewport = iced_graphics::Viewport::with_physical_size(Size::new(w, h), 1.0);
    renderer.draw(&mut pixmap.as_mut(), &mut mask, &viewport, &[Rectangle::with_size(size)], Color::TRANSPARENT);

    let left_ink = (0..40u32).any(|x| (0..h).any(|y| pixmap.pixel(x, y).unwrap().alpha() > 32));
    let right_xs: Vec<u32> = (40..w).filter(|&x| (0..h).any(|y| pixmap.pixel(x, y).unwrap().alpha() > 0)).collect();
    assert!(left_ink, "expected visible glyphs to the left of the excluded rect");
    assert!(right_xs.is_empty(), "expected zero ink inside the excluded dialog rect, got x={right_xs:?}");
}

#[test]
fn sprite_button_text_shadow_draws_dark_offset_pixels() {
    crate::load_test_fonts();
    let font = iced_core::Font::with_name("Liberation Sans");
    let (w, h) = (96u32, 32u32);
    let size = Size::new(w as f32, h as f32);

    let render = |shadow: bool| {
        let widget: SpriteButton<'_, ()> = SpriteButton::new("btn")
            .backdrop(Some(Color::from_rgb8(180, 180, 180)))
            .label("123", font, 16.0, Color::WHITE)
            .text_shadow(shadow.then(|| crate::shadow_offset_logical(1.0)));
        let mut renderer = iced_tiny_skia::Renderer::new(font, Pixels(16.0));
        let element: Element<'_, (), iced_core::Theme, iced_tiny_skia::Renderer> = widget.into();
        let cache = iced_runtime::user_interface::Cache::default();
        let mut ui = iced_runtime::UserInterface::build(element, size, cache, &mut renderer);
        let style = renderer::Style { text_color: Color::WHITE };
        ui.draw(&mut renderer, &iced_core::Theme::Dark, &style, mouse::Cursor::Unavailable);
        let mut pixmap = tiny_skia::Pixmap::new(w, h).expect("pixmap");
        let mut mask = tiny_skia::Mask::new(w, h).expect("mask");
        let viewport = iced_graphics::Viewport::with_physical_size(Size::new(w, h), 1.0);
        renderer.draw(&mut pixmap.as_mut(), &mut mask, &viewport, &[Rectangle::with_size(size)], Color::TRANSPARENT);
        pixmap
    };

    let dark_pixels = |pm: &tiny_skia::Pixmap| -> usize {
        (0..w)
            .flat_map(|x| (0..h).map(move |y| (x, y)))
            .filter(|&(x, y)| {
                let p = pm.pixel(x, y).unwrap();
                p.red() < 80 && p.green() < 80 && p.blue() < 80
            })
            .count()
    };

    let plain = render(false);
    let shadowed = render(true);
    assert_eq!(dark_pixels(&plain), 0, "plain white label on light backdrop must have no dark shadow pixels");
    assert!(dark_pixels(&shadowed) > 0, "text_shadow(Some(..)) must draw dark drop-shadow pixels");
}

#[test]
fn portrait_progress_overlay_renders_training_and_improvement_bars() {
    let (w, h) = (48u32, 48u32);
    let size = Size::new(w as f32, h as f32);
    let render = |overlay: PortraitProgressOverlay| {
        let mut renderer = iced_tiny_skia::Renderer::new(iced_core::Font::DEFAULT, Pixels(12.0));
        let element: Element<'_, (), iced_core::Theme, iced_tiny_skia::Renderer> = overlay.into();
        let cache = iced_runtime::user_interface::Cache::default();
        let mut ui = iced_runtime::UserInterface::build(element, size, cache, &mut renderer);
        let style = renderer::Style { text_color: Color::WHITE };
        ui.draw(&mut renderer, &iced_core::Theme::Dark, &style, mouse::Cursor::Unavailable);
        let mut pixmap = tiny_skia::Pixmap::new(w, h).expect("pixmap");
        let mut mask = tiny_skia::Mask::new(w, h).expect("mask");
        let viewport = iced_graphics::Viewport::with_physical_size(Size::new(w, h), 1.0);
        renderer.draw(&mut pixmap.as_mut(), &mut mask, &viewport, &[Rectangle::with_size(size)], Color::TRANSPARENT);
        pixmap
    };

    // `iced_tiny_skia` renders BGRA into `tiny_skia::Pixmap`, so `(p.blue(), p.green(), p.red(), p.alpha())` is RGBA.
    let rgba = |pm: &tiny_skia::Pixmap, x: u32, y: u32| {
        let p = pm.pixel(x, y).unwrap();
        (p.blue(), p.green(), p.red(), p.alpha())
    };

    // Idle: completely transparent.
    let idle = render(PortraitProgressOverlay::new(None, None));
    assert!(idle.pixels().iter().all(|p| p.alpha() == 0), "idle overlay must draw nothing");

    // Training only (50%): green on left half, red on right half.
    let training = render(PortraitProgressOverlay::new(Some(0.5), None));
    let (lr, lg, _lb, la) = rgba(&training, 10, 24);
    let (rr, rg, _rb, ra) = rgba(&training, 38, 24);
    assert!(la > 0 && lg > lr, "left half must be green, got rgba=({lr},{lg},{_lb},{la})");
    assert!(ra > 0 && rr > rg, "right half must be red, got rgba=({rr},{rg},{_rb},{ra})");

    // Both active (50% each): top-left green, bottom-left yellow, right halves red.
    let both = render(PortraitProgressOverlay::new(Some(0.5), Some(0.5)));
    let (tlr, tlg, _tlb, _) = rgba(&both, 10, 10);
    let (blr, blg, blb, _) = rgba(&both, 10, 38);
    let (trr, trg, _, _) = rgba(&both, 38, 10);
    let (brr, brg, _, _) = rgba(&both, 38, 38);
    assert!(tlg > tlr, "top-left must be green, got ({tlr},{tlg})");
    assert!(blr > 80 && blg > 80 && blb < 40, "bottom-left must be yellow, got ({blr},{blg},{blb})");
    assert!(trr > trg, "top-right must be red, got ({trr},{trg})");
    assert!(brr > brg, "bottom-right must be red, got ({brr},{brg})");
}
