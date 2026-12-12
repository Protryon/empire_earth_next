//! A multi-line edit box with its scroll bar, kept by a screen model rather than a form (`UIEditBox` with
//! `kEditBoxMultiLine`, its `UIScrollBar` and that bar's `UISlider`): the box's lines as it wraps its text
//! ([`crate::plat_ui::edit`]'s `SetText`), which of them show, and its bar's thumb ([`crate::plat_ui::slider`] over the bar's layout,
//! [`crate::plat_ui::scrollbar::layout`]), all from the box's text and its bar's value. A model keeps only those two; this
//! module derives the rest whenever it is asked, as the box held it.
//!
//! The box is the steady one, after its first frame: the constructor leaves the text area's right edge at the bar's
//! left (`mRectangle.right - kScrollBarWidth`), and the first `CheckScrollBar` (each frame's `CopyData`) moves it in by
//! the border, where it stays. Its width wraps the text.

use crate::plat_ui::edit::{Edit, EditFields, EditHost, EditState, SCROLL_BAR_WIDTH};
use crate::plat_ui::rect::{UiPoint, UiRect};
use crate::plat_ui::slider::{SliderFields, SliderHost};
use crate::plat_ui::text::Platform;

/// The box as its form row made it: its rectangle (on the form, whole pixels), its border and its font's height
/// (`GEFont::GetHeight`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextBoxGeometry {
    pub rect: UiRect,
    pub border: u32,
    pub font_height: i32,
}

/// What the box shows: its lines (line ends dropped, as it draws them), the first one shown (its bar's value), how
/// many it shows at once, and its bar while the lines overflow the box.
#[derive(Clone, Debug, PartialEq)]
pub struct TextBoxView {
    pub lines: Vec<Vec<u8>>,
    pub top: u32,
    pub visible: u32,
    pub bar: Option<BarView>,
}

/// The scroll bar: its rectangle, its slider's (the thumb's track) and the thumb.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BarView {
    pub rect: UiRect,
    pub track: UiRect,
    pub thumb: UiRect,
}

/// An input on the box's bar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BarInput {
    /// An arrow: a line up (-1) or down (1) (`UIScrollBar::IncrementBy`).
    Step(i32),
    /// The thumb dragged to a point (its leading edge's: `UISlider`'s press on the thumb and move).
    DragTo(UiPoint),
    /// A click on the track released at a point (`UISlider::ButtonUp`: a page toward it).
    ReleaseAt(UiPoint),
}

impl TextBoxGeometry {
    /// The text area the box wraps its lines in (its steady one: the border inside the box, the bar's width off its
    /// right).
    fn text_area(&self) -> UiRect {
        let (r, b) = (self.rect, self.border as f32);
        UiRect::new(r.left + b, r.top + b, r.right - SCROLL_BAR_WIDTH - b, r.bottom - b)
    }

    /// The lines the box shows at once (the constructor's: its text area's height in font heights, floored).
    pub fn visible(&self) -> u32 {
        let (r, b) = (self.rect, self.border as f32);
        let height = (r.bottom - b) - (r.top + b);
        if self.font_height <= 0 {
            return 0;
        }
        crate::plat_ui::rect::um_floor(height / self.font_height as f32) as u32
    }

    /// The bar as the constructor laid it out (at the text area's top right as the constructor had it, the box's
    /// height long) and its slider, the range and value set as the box sets them.
    fn slider(&self, range: u32, value: u32) -> (UiRect, PureSlider) {
        let (r, b) = (self.rect, self.border as f32);
        let at = UiPoint { x: r.right - SCROLL_BAR_WIDTH, y: r.top + b };
        let layout = crate::plat_ui::scrollbar::layout(at, (r.bottom - b) - (r.top + b), 1);
        let mut slider = PureSlider { f: blank_slider(), rect: layout.slider };
        crate::plat_ui::slider::init(&mut slider.f, &layout.slider, 1);
        slider.f.page_size = self.visible().saturating_sub(1);
        crate::plat_ui::slider::set_range(&mut slider, 0, range);
        crate::plat_ui::slider::set_current_range_value(&mut slider, value as i32);
        (layout.rect, slider)
    }
}

/// The text's lines as the box wraps them (`SetText`), each with its terminator and line end as the box keeps them.
fn wrap(geometry: &TextBoxGeometry, text: &[u8], measure: &mut dyn FnMut(&[u8]) -> f32) -> Vec<Vec<u8>> {
    let area = geometry.text_area();
    let state = EditState {
        f: EditFields { char_scroll: 1, max_chars: 0, visible_line_count: geometry.visible(), ..EditFields::default() },
        text: area,
        rect: geometry.rect,
        border: geometry.border,
    };
    let mut host =
        PureEdit { s: state, lines: vec![crate::plat_ui::text::empty()], measure, font_height: geometry.font_height };
    let mut edit = Edit::new(&Platform, &mut host);
    edit.set_text(&crate::plat_ui::text::from_bytes(text));
    edit.finish();
    host.lines
}

/// A line as the box draws it: its text before the terminator, without its line end.
fn shown(line: &[u8]) -> Vec<u8> {
    let end = line.iter().position(|&c| c == 0).unwrap_or(line.len());
    let mut text = line[..end].to_vec();
    if text.last() == Some(&b'\n') {
        text.pop();
    }
    text
}

/// The bar's rectangle (where it stands while the lines overflow).
pub fn bar_rect(geometry: &TextBoxGeometry) -> UiRect {
    geometry.slider(0, 0).0
}

/// What the box with text `text` and bar value `top` shows; `measure` is the box's font's width of a text.
pub fn view(geometry: &TextBoxGeometry, text: &[u8], top: u32, measure: &mut dyn FnMut(&[u8]) -> f32) -> TextBoxView {
    let lines: Vec<Vec<u8>> = wrap(geometry, text, measure).iter().map(|l| shown(l)).collect();
    let visible = geometry.visible();
    let range = (lines.len() as u32).saturating_sub(visible);
    let bar = (lines.len() > visible as usize).then(|| {
        let (rect, slider) = geometry.slider(range, top);
        BarView { rect, track: slider.rect, thumb: slider.f.thumb }
    });
    let top = bar.map_or(0, |_| top.min(range));
    TextBoxView { lines, top, visible, bar }
}

/// The bar's value after `input`, for a box of `lines` lines whose bar's value is `top` (the value unchanged while the
/// lines fit: no bar).
pub fn scroll(geometry: &TextBoxGeometry, lines: usize, top: u32, input: BarInput) -> u32 {
    let range = (lines as u32).saturating_sub(geometry.visible());
    if range == 0 {
        return top;
    }
    let (_, mut slider) = geometry.slider(range, top.min(range));
    match input {
        BarInput::Step(by) => {
            let value = slider.f.current.wrapping_add(by);
            crate::plat_ui::slider::set_current_range_value(&mut slider, value);
        }
        BarInput::DragTo(at) => crate::plat_ui::slider::drag_to(&mut slider, at),
        BarInput::ReleaseAt(at) => crate::plat_ui::slider::button_up(&mut slider, at),
    }
    slider.f.current.max(0) as u32
}

fn blank_slider() -> SliderFields {
    SliderFields {
        thumb: UiRect::default(),
        copied_thumb: UiRect::default(),
        thumb_bitmap: 0,
        style: 1,
        pixels_per_unit: 0.0,
        units_per_pixel: 0.0,
        current: 0,
        page_size: 0,
        range: 0,
        min_range: 0,
        max_range: 0,
        min_pixel: 0,
        max_pixel: 0,
        max_thumb_pixel: 0,
        drag_offset: 0,
        is_dragging: false,
    }
}

/// The bar's slider with no control around it.
struct PureSlider {
    f: SliderFields,
    rect: UiRect,
}

impl SliderHost for PureSlider {
    fn load(&self) -> SliderFields {
        self.f
    }
    fn store(&mut self, fields: &SliderFields) {
        self.f = *fields;
    }
    fn rectangle(&self) -> UiRect {
        self.rect
    }
    fn set_dirty(&mut self) {}
    fn change_range(&mut self, value: u32) {
        self.f.current = value as i32;
    }
    fn base_set_location(&mut self, at: UiPoint) {
        let (w, h) = (self.rect.width(), self.rect.height());
        self.rect = UiRect::new(at.x, at.y, at.x + w, at.y + h);
    }
}

/// The box's text model with no control around it: its lines, its members and its font's widths. Its bar stays at
/// the top while the text is set (`SetText` puts the caret at the start).
struct PureEdit<'a> {
    s: EditState,
    lines: Vec<Vec<u8>>,
    measure: &'a mut dyn FnMut(&[u8]) -> f32,
    font_height: i32,
}

impl EditHost for PureEdit<'_> {
    fn load(&self) -> EditState {
        self.s
    }
    fn store(&mut self, s: &EditState) {
        self.s = *s;
    }
    fn line_count(&self) -> usize {
        self.lines.len()
    }
    fn line(&self, i: usize) -> Vec<u8> {
        self.lines.get(i).cloned().unwrap_or_else(crate::plat_ui::text::empty)
    }
    fn set_line(&mut self, i: usize, text: &[u8]) {
        if let Some(line) = self.lines.get_mut(i) {
            *line = text.to_vec();
        }
    }
    fn insert_line(&mut self, i: usize, text: &[u8]) {
        self.lines.insert(i.min(self.lines.len()), text.to_vec());
    }
    fn erase_line(&mut self, i: usize) {
        if i < self.lines.len() {
            self.lines.remove(i);
        }
    }
    fn keep_first_line(&mut self) {
        self.lines.truncate(1);
    }
    fn text_width(&mut self, text: &[u8]) -> f32 {
        let end = text.iter().position(|&c| c == 0).unwrap_or(text.len());
        (self.measure)(&text[..end])
    }
    fn font_height(&self) -> i32 {
        self.font_height
    }
    fn has_scroll_bar(&self) -> bool {
        true
    }
    fn scroll_value(&self) -> i32 {
        0
    }
    fn scroll_max(&self) -> i32 {
        0
    }
    fn set_scroll_value(&mut self, _: u32) {}
    fn set_scroll_range(&mut self, _: u32, _: u32) {}
    fn scroll_set_location(&mut self, _: UiPoint) {}
    fn set_dirty(&mut self) {}
    fn set_rectangle(&mut self, r: &UiRect) {
        self.s.rect = *r;
    }
    fn base_set_rectangle(&mut self, r: &UiRect) {
        self.s.rect = *r;
    }
    fn base_set_location(&mut self, at: UiPoint) {
        let (w, h) = (self.s.rect.width(), self.s.rect.height());
        self.s.rect = UiRect::new(at.x, at.y, at.x + w, at.y + h);
    }
    fn fire(&mut self, _: u32) {}
}

#[cfg(test)]
#[path = "text_box_tests.rs"]
mod tests;
