//! Text laid out the toolkit's way for the iced screens: the toolkit's own font (the same face, pixel size and
//! style: its whole-pixel advances, ascent and line height) breaks the lines (`ee_ui::wrap`, the multi-line label's
//! word wrap) and places each glyph; iced ([`ee_iced::PlacedText`]) rasterizes them. Only the glyphs' antialiasing then
//! differs from the toolkit's screen.

use ee_base::plat_ui::font::{create_font, PlatFont};
use ee_iced::{LineMetrics, PlacedGlyph, PlacedText};
use iced_core::font::Weight;
use iced_core::{Color, Font, Rectangle};

use super::theme;

/// `kScrollBarWidth` (20, `ee_ui` label_fit.rs) plus the pixel between it and the text: what a multi-line label's
/// text loses to its scroll bar.
const SCROLL_BAR_SPAN: f32 = 20.0 + 1.0;

/// A face of the toolkit's ("Tahoma", the built-in Liberation Sans, or "Times New Roman", Liberation Serif).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Face {
    Sans,
    Serif,
}

/// One toolkit font at a pixel size (`GEFont(name, size)`: the em `size` pixels tall).
pub struct ToolkitFont {
    plat: Box<PlatFont>,
    font: Font,
    size: f32,
    metrics: LineMetrics,
}

impl ToolkitFont {
    /// The font `face` at `px` pixels (bold or not); `None` when the built-in faces are not registered.
    pub fn new(face: Face, px: u32, bold: bool) -> Option<ToolkitFont> {
        let (name, faces, font): (&[u8], _, _) = match face {
            Face::Sans => (b"Arial", ee_base::plat_ui::font::builtin_sans(), theme::sans as fn(Weight) -> Font),
            Face::Serif => (b"Times New Roman", ee_base::plat_ui::font::builtin_serif(), theme::serif),
        };
        let plat = create_font(name, -(px as i32), bold, false, false, true)?;
        let metrics = LineMetrics::from_face(faces[usize::from(bold)])?;
        Some(ToolkitFont {
            plat,
            font: font(if bold { Weight::Bold } else { Weight::Normal }),
            size: px as f32,
            metrics,
        })
    }

    /// The ascent in whole pixels (the baseline's distance below a line's top).
    pub fn ascent(&self) -> i32 {
        self.plat.metrics().ascent
    }

    /// A line's height (`ascent + descent`, the toolkit's line pitch).
    pub fn line_height(&self) -> i32 {
        self.plat.metrics().height
    }

    /// The width of `text` (the sum of its whole-pixel advances).
    pub fn measure(&self, text: &str) -> i32 {
        self.plat.measure(text.as_bytes())
    }

    /// `text` broken into the lines a multi-line label `width` pixels wide shows (`UITextLabel::SetText`).
    pub fn wrap(&self, text: &str, width: f32) -> Vec<String> {
        let mut source = text.as_bytes().to_vec();
        source.push(0);
        let mut lines = Vec::new();
        ee_ui::wrap::split_lines(
            &ee_ui::text::Platform,
            &mut |word: &[u8]| self.plat.measure(word) as f32,
            &source,
            width,
            &mut |line: &[u8]| lines.push(String::from_utf8_lossy(line).into_owned()),
        );
        lines
    }

    /// The glyphs of `line` with the pen starting at `x` on `baseline`.
    pub fn place(&self, line: &str, x: f32, baseline: f32, out: &mut Vec<PlacedGlyph>) {
        let mut pen = x;
        let mut buf = [0u8; 4];
        for ch in line.chars() {
            out.push(PlacedGlyph { ch, x: pen, baseline });
            pen += self.plat.measure(ch.encode_utf8(&mut buf).as_bytes()) as f32;
        }
    }

    /// The widget drawing `glyphs` in this font.
    pub fn text(&self, glyphs: Vec<PlacedGlyph>, color: Color) -> PlacedText {
        PlacedText::new(glyphs, self.font, self.size, self.metrics, color)
    }
}

/// A multi-line text label's glyphs (`UITextLabel` with lines: word-wrapped to its text rectangle, each line a line
/// height below the last, left aligned), relative to the label's control rectangle `rect` (inclusive pixels, as
/// `theme::scale_frac_rect` gives it). The text rectangle is the control's inset by the border and a pixel
/// (`label_fit::location_rects`); the scroll bar's strip comes off its right when the lines overflow it, or always
/// when `scroll_strip` (a label whose lines were split while its scroll bar was up keeps them) -> the glyphs and
/// the lines' total height.
pub fn multi_line_label(
    font: &ToolkitFont,
    text: &str,
    rect: Rectangle,
    border: f32,
    scroll_strip: bool,
) -> (Vec<PlacedGlyph>, f32) {
    let inset = 1.0 + border;
    let width = rect.width - 1.0 - 2.0 * inset;
    let height = font.line_height() as f32;
    let mut lines = font.wrap(text, if scroll_strip { width - SCROLL_BAR_SPAN } else { width });
    if !scroll_strip && lines.len() as f32 * height > rect.height - 1.0 - 2.0 * inset {
        lines = font.wrap(text, width - SCROLL_BAR_SPAN);
    }
    let mut glyphs = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let baseline = inset + i as f32 * height + font.ascent() as f32;
        font.place(line, inset, baseline, &mut glyphs);
    }
    (glyphs, lines.len() as f32 * height)
}

/// A one-line label's glyphs centred in its control rectangle `rect` (inclusive pixels), relative to the rectangle:
/// the text's whole-pixel width and its line centred in the rectangle's extent (`UiRect::width()`, a pixel less than
/// the inclusive count), floored. Measured on the briefing's title at 1024 x 768 (Tahoma 24 in a 946 x 39 control):
/// its ink starts at x 453, rows 18 to 40, as the toolkit's.
pub fn centered_label(font: &ToolkitFont, text: &str, rect: Rectangle) -> Vec<PlacedGlyph> {
    let x = ((rect.width - 1.0 - font.measure(text) as f32) * 0.5).floor();
    let top = ((rect.height - 1.0 - font.line_height() as f32) * 0.5).floor();
    let mut glyphs = Vec::new();
    font.place(text, x, top + font.ascent() as f32, &mut glyphs);
    glyphs
}

#[cfg(test)]
#[path = "toolkit_text_tests.rs"]
mod tests;

/// `SetupFont`'s pixel size for a font that scales to the window (multi-line labels, list and combo boxes): the
/// table font's line height by the window's height over the form's designed height, floored, as
/// `CreateClosestFont` sizes it (`height * 72 / 96 + 1`).
pub fn window_scaled_px(table_font: &ToolkitFont, window_height: f32, designed_height: f32) -> u32 {
    let height = (table_font.line_height() as f32 * window_height / designed_height).floor() as i64;
    (height * 72 / 96 + 1) as u32
}

/// A screen's toolkit fonts, made once per face, size and style (a font renders its glyph table when made).
#[derive(Default)]
pub struct FontCache(std::cell::RefCell<Vec<(FontKey, std::rc::Rc<ToolkitFont>)>>);

/// A [`FontCache`] entry's face, pixel size and boldness.
type FontKey = (Face, u32, bool);

impl FontCache {
    /// The font `face` at `px` (bold or not), made on first use; `None` when the faces are not registered.
    pub fn get(&self, face: Face, px: u32, bold: bool) -> Option<std::rc::Rc<ToolkitFont>> {
        let key = (face, px, bold);
        if let Some((_, f)) = self.0.borrow().iter().find(|(k, _)| *k == key) {
            return Some(f.clone());
        }
        let font = std::rc::Rc::new(ToolkitFont::new(face, px, bold)?);
        self.0.borrow_mut().push((key, font.clone()));
        Some(font)
    }
}
