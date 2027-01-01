use super::*;

#[test]
fn each_shipped_language_has_lobby_fonts() {
    for pack in ee_base::util::strings::languages() {
        let fonts = LobbyFonts::for_language(&pack.tag);
        assert_eq!(fonts.language, pack.tag);
        assert!(fonts.all().iter().all(|f| f.points > 0));
    }
}

#[test]
fn point_sizes_become_the_platform_fonts_pixels() {
    let en = LobbyFonts::for_language("en");
    // 10 pt at 96 dpi: 13 px; 11 pt: 15 px; 16 pt: 21 px (MulDiv rounds)
    assert_eq!(en.get(LobbyFontId::Default).px(1.0), 13);
    assert_eq!(en.get(LobbyFontId::Medium).px(1.0), 15);
    assert_eq!(en.all()[4].px(1.0), 21);
    // scaled with the surface: floor(13 * 1.25 + 0.5)
    assert_eq!(en.get(LobbyFontId::Default).px(1.25), 16);
    assert!(en.get(LobbyFontId::Bold).bold && !en.get(LobbyFontId::Default).bold);
}

#[test]
fn languages_map_to_their_lobby_translation() {
    assert_eq!(language_of(0x0409), "en");
    assert_eq!(language_of(0x0405), "cs");
    assert_eq!(language_of(0x0407), "de");
    assert_eq!(language_of(0x0412), "ko");
    assert_eq!(language_of(0x0416), "pt-BR");
    assert_eq!(language_of(0x0404), "zh-TW");
    assert_eq!(language_of(0x0804), "zh-CN");
    assert_eq!(LobbyFonts::for_language("zh-CN").language, "zh-CN");
    assert_eq!(LobbyFonts::for_language("xx").language, "en");
    assert_eq!(LobbyFonts::for_language("fr").get(LobbyFontId::Medium).points, 9);
    assert_eq!(LobbyFonts::for_language("ko").get(LobbyFontId::Default).face, LobbyFace::MalgunGothic);
}

#[test]
fn lobby_text_is_mono_where_the_lobby_draws_1_to_1() {
    crate::iced_ui::theme::load_test_fonts();
    let mut cache = FontCache::default();
    let default = LobbyFonts::for_language("en").get(LobbyFontId::Default);
    // 1024 x 768 at render scale 1: the lobby's logical font, without smoothing
    let t = lobby_text(&cache, default, 1.0, "Join Game", Color::WHITE).expect("the faces");
    assert!(t.mono_bitmap().is_some());
    // a scaled window or a scaled frame: the lobby smooths its font (EeWonPlatFont::for_scale)
    assert!(lobby_text(&cache, default, 1.25, "Join Game", Color::WHITE).expect("the faces").mono_bitmap().is_none());
    cache.set_render_scale(2.0);
    assert!(lobby_text(&cache, default, 1.0, "Join Game", Color::WHITE).expect("the faces").mono_bitmap().is_none());
    // the label's size: its whole-pixel width and the font's line height (Tahoma 10 pt: 13 px)
    cache.set_render_scale(1.0);
    let (_, size) = lobby_label(&cache, default, 1.0, "Join Game", Color::WHITE).expect("the faces");
    let font = cache.get(Face::Sans, 13, false).expect("the faces");
    assert_eq!(size, Size::new(font.measure("Join Game") as f32, font.line_height() as f32));
}

#[test]
fn a_lobby_paragraph_wraps_its_lines_one_line_height_apart_and_centres_them() {
    crate::iced_ui::theme::load_test_fonts();
    let cache = FontCache::default();
    let default = LobbyFonts::for_language("en").get(LobbyFontId::Default);
    let font = cache.get(Face::Sans, default.px(1.0), false).expect("the faces");
    let text = "Welcome to the lobby. If you want to play on the LAN, hit the button.\nSecond paragraph";
    let p = lobby_paragraph(&cache, default, 1.0, text, Color::WHITE, 150.0, true).expect("the faces");
    assert!(p.mono_bitmap().is_some(), "mono where the lobby draws 1:1");
    let lines = p.lines();
    let mut want: Vec<String> =
        font.wrap(text.split('\n').next().unwrap(), 150.0).iter().map(|l| l.trim_end().to_owned()).collect();
    want.push("Second paragraph".to_owned());
    assert!(want.len() > 2, "{want:?}");
    assert_eq!(lines, want);
    let mut baselines: Vec<f32> = p.glyphs().iter().map(|g| g.baseline).collect();
    baselines.dedup();
    let lh = font.line_height() as f32;
    assert!(baselines.windows(2).all(|w| w[1] - w[0] == lh), "{baselines:?}");
    // centred: the last line's first glyph half its slack in
    let last = p.glyphs().iter().find(|g| g.baseline == *baselines.last().unwrap()).unwrap();
    assert_eq!(last.x, ((150.0 - font.measure("Second paragraph") as f32) / 2.0).floor());
    // left: from 0; a sized label is its own size
    let left = lobby_paragraph(&cache, default, 1.0, "Second paragraph", Color::WHITE, 150.0, false).unwrap();
    assert_eq!(left.glyphs()[0].x, 0.0);
    assert!(lobby_sized_label(&cache, default, 1.0, "Login", Color::WHITE).is_some());
}

#[test]
fn a_long_name_ends_in_an_ellipsis_inside_its_box() {
    crate::iced_ui::theme::load_test_fonts();
    let cache = FontCache::default();
    let font = LobbyFonts::for_language("en").get(LobbyFontId::Default);
    for scale in [0.78, 1.0, 1.875] {
        let width = 122.0 * scale;
        let f = cache.get(Face::Sans, font.px(scale), font.bold).unwrap();
        let long = lobby_fitting(&cache, font, scale, "Sir Reginald Fortescue-Smythe the Third", width);
        assert!(long.starts_with("Sir") && long.ends_with("..."), "{scale}: {long}");
        assert!(f.measure(&long) as f32 <= width, "{scale}: {long}");
        assert_eq!(lobby_fitting(&cache, font, scale, "Caesar", width), "Caesar");
    }
}
