use super::*;

fn bold16() -> ToolkitFont {
    theme::load_test_fonts();
    ToolkitFont::new(Face::Sans, 16, true).expect("the built-in faces")
}

#[test]
fn the_toolkit_font_metrics() {
    let f = bold16();
    // Liberation Sans Bold at 16 px: win ascent 1854, descent 434 of 2048, rounded
    assert_eq!((f.ascent(), f.line_height()), (14, 17));
    assert_eq!(f.measure(""), 0);
    // whole-pixel advances, no kerning: a word is the sum of its letters
    assert_eq!(f.measure("AV"), f.measure("A") + f.measure("V"));
    assert!(ToolkitFont::new(Face::Serif, 24, false).is_some());
}

#[test]
fn glyphs_advance_by_whole_pixels() {
    let f = bold16();
    let mut g = Vec::new();
    f.place("Hi!", 3.0, 20.0, &mut g);
    assert_eq!(g.len(), 3);
    assert_eq!(g[0], PlacedGlyph { ch: 'H', x: 3.0, baseline: 20.0 });
    assert_eq!(g[1].x, 3.0 + f.measure("H") as f32);
    assert_eq!(g[2].x, 3.0 + f.measure("Hi") as f32);
    assert!(g.iter().all(|p| p.x.fract() == 0.0 && p.baseline == 20.0));
}

#[test]
fn a_label_wraps_by_words_at_its_text_width() {
    let f = bold16();
    let words = "alpha beta gamma delta epsilon zeta eta theta";
    // a 1000 px control: one line
    let rect = Rectangle { x: 0.0, y: 0.0, width: 1000.0, height: 300.0 };
    let (glyphs, height) = multi_line_label(&f, words, rect, 0.0, false);
    assert_eq!(height, 17.0);
    assert_eq!(glyphs[0], PlacedGlyph { ch: 'a', x: 1.0, baseline: 15.0 });
    // narrower than the text: whole words per line, each line 17 px below the last, every pen from the left
    let width = f.measure("alpha beta gamma ") as f32 + 3.0;
    let rect = Rectangle { width, ..rect };
    let (glyphs, height) = multi_line_label(&f, words, rect, 0.0, false);
    assert_eq!(f.wrap(words, width - 3.0)[0], "alpha beta gamma ");
    assert!(height >= 3.0 * 17.0);
    let second = glyphs.iter().find(|g| g.ch == 'd').expect("delta");
    assert_eq!((second.x, second.baseline), (1.0, 15.0 + 17.0));
}

#[test]
fn an_overflowing_label_wraps_narrower_for_its_scroll_bar() {
    let f = bold16();
    let text = "word ".repeat(60);
    let rect = Rectangle { x: 0.0, y: 0.0, width: 200.0, height: 40.0 };
    let (_, height) = multi_line_label(&f, &text, rect, 0.0, false);
    let narrow = f.wrap(&text, 200.0 - 3.0 - SCROLL_BAR_SPAN).len() as f32 * 17.0;
    assert_eq!(height, narrow);
}

#[test]
fn a_centered_label() {
    let f = bold16();
    let rect = Rectangle { x: 0.0, y: 0.0, width: 101.0, height: 31.0 };
    let g = centered_label(&f, "Hi", rect);
    let w = f.measure("Hi") as f32;
    assert_eq!(g[0].x, ((100.0 - w) * 0.5).floor());
    // (31 - 1 - 17) / 2 = 6.5: six rows down, the baseline the ascent below
    assert_eq!(g[0].baseline, 6.0 + 14.0);
}

#[test]
fn window_scaled_sizes_follow_the_toolkit() {
    let f = bold16();
    // Tahoma 16 bold (17 px lines) on an 800 x 600 form: 16 px at 768 rows, 13 at 600, 23 at 1080
    assert_eq!(window_scaled_px(&f, 768.0, 600.0), 16);
    assert_eq!(window_scaled_px(&f, 600.0, 600.0), 13);
    assert_eq!(window_scaled_px(&f, 1080.0, 600.0), 23);
}

#[test]
fn the_cache_makes_each_font_once() {
    theme::load_test_fonts();
    let cache = FontCache::default();
    let a = cache.get(Face::Sans, 16, true).expect("a font");
    let b = cache.get(Face::Sans, 16, true).expect("a font");
    assert!(std::rc::Rc::ptr_eq(&a, &b));
    assert!(!std::rc::Rc::ptr_eq(&a, &cache.get(Face::Sans, 16, false).expect("a font")));
}

#[test]
fn a_kept_scroll_strip_narrows_the_lines() {
    let f = bold16();
    let text = "word ".repeat(12);
    let rect = Rectangle { x: 0.0, y: 0.0, width: 200.0, height: 400.0 };
    let (_, plain) = multi_line_label(&f, &text, rect, 0.0, false);
    let (_, kept) = multi_line_label(&f, &text, rect, 0.0, true);
    assert_eq!(plain, f.wrap(&text, 197.0).len() as f32 * 17.0);
    assert_eq!(kept, f.wrap(&text, 197.0 - SCROLL_BAR_SPAN).len() as f32 * 17.0);
}
