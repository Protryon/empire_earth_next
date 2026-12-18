//! The toolkit's combo box drop-down (UIComboBox's list, a UILBString), shared by the screens whose boxes open one
//! (Random Map Setup's, and port: Diplomacy's computer menu).

use ee_iced::{BevelRect, Element, ProbeWrap, UiRenderer};
use iced_core::{Color, Length, Rectangle, Size};
use iced_widget::{button, column, container, scrollable, Space, Stack};

use super::theme::{self, DESIGN};
use super::toolkit_text::{ControlFont, TextLayout};

/// The drop-down at 1024 x 768 (measured): its line pitch, its sunken bevel, the lines it shows before scrolling, and
/// the selection's colour.
pub(crate) const LIST_LINE_PITCH: f32 = 17.0;
pub(crate) const LIST_BEVEL: f32 = 2.0;
pub(crate) const LIST_MAX_LINES: usize = 10;
const LIST_SELECTION: Color = Color::from_rgb(0.0, 0.0, 1.0);

/// The open list of the combo box at `rect` in a window of `size`: `options` in order, `selected` highlighted, a click
/// on line k -> `on_select(k)`, probed as `probe` (the fixture tells the open drop-down from the closed screen by it).
/// None without options.
#[allow(clippy::too_many_arguments)]
pub(crate) fn drop_list<'a, M: Clone + 'a, R: UiRenderer + 'static>(
    rect: Rectangle,
    size: Size,
    options: &[String],
    selected: Option<usize>,
    layout: &TextLayout<'_>,
    font: ControlFont,
    probe: &'static str,
    on_select: impl Fn(usize) -> M,
) -> Option<Element<'a, M, R>> {
    let line = LIST_LINE_PITCH * size.height / DESIGN.height;
    drop_list_pitched(rect, size, options, selected, layout, font, line, probe, on_select)
}

/// port: [`drop_list`] with a line every `line` window pixels (Diplomacy's computer menu: a line as high as a name
/// cell, its text in the names' font).
#[allow(clippy::too_many_arguments)]
pub(crate) fn drop_list_pitched<'a, M: Clone + 'a, R: UiRenderer + 'static>(
    rect: Rectangle,
    size: Size,
    options: &[String],
    selected: Option<usize>,
    layout: &TextLayout<'_>,
    font: ControlFont,
    line: f32,
    probe: &'static str,
    on_select: impl Fn(usize) -> M,
) -> Option<Element<'a, M, R>> {
    if options.is_empty() {
        return None;
    }
    let sy = size.height / DESIGN.height;
    // measured at 1024 x 768: right under the text box, one pixel in on the left, a 2 px sunken bevel around a black
    // list, a line every 17 px from 2 px in, the selection pure blue from the line's top for 16 px, white text in the
    // combo box's font
    let border = LIST_BEVEL * sy;
    let shown = LIST_MAX_LINES.min(options.len());
    let popup_h = shown as f32 * line + 3.0 * border;
    let (x, w) = (rect.x + sy, rect.width - sy);
    let y =
        if rect.y + rect.height + popup_h <= size.height { rect.y + rect.height } else { (rect.y - popup_h).max(0.0) };
    let mut layers: Vec<Element<'a, M, R>> = vec![BevelRect::new(Color::BLACK, border, false).into()];
    let mut scroll_rows = Vec::new();
    for (idx, opt) in options.iter().enumerate() {
        let item_rect = Rectangle { x: 0.0, y: 0.0, width: w - border, height: line };
        let label: Element<'a, M, R> = match layout.combo(opt, item_rect, font, 0.0, Color::WHITE) {
            Some(t) => t.into(),
            None => Space::new().into(),
        };
        let mut item = Stack::new();
        if Some(idx) == selected {
            item = item.push(
                container(Space::new())
                    .width(Length::Fill)
                    .height(Length::Fixed(line - sy))
                    .style(|_| container::Style { background: Some(LIST_SELECTION.into()), ..Default::default() }),
            );
        }
        let item = button(item.push(label).width(Length::Fill).height(Length::Fill))
            .on_press(on_select(idx))
            .padding(0)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(|_theme, _status| button::Style { background: None, ..Default::default() });
        if shown < options.len() {
            scroll_rows.push(item.height(Length::Fixed(line)).into());
        } else {
            let top = border + idx as f32 * line;
            layers.push(theme::place(item, sy, top, Length::Fixed(w - border - sy), Length::Fixed(line)));
        }
    }
    // Keep the bevel fixed around a long list. The whole column is in the options' order so a scrolled click still
    // sends the option's index (for instance, 19 for twenty starting citizens).
    if !scroll_rows.is_empty() {
        let list = scrollable(column(scroll_rows).width(Length::Fill)).width(Length::Fill).height(Length::Fill);
        layers.push(theme::place(list, sy, border, Length::Fixed(w - border - sy), Length::Fixed(shown as f32 * line)));
    }
    let list = Stack::with_children(layers).width(Length::Fixed(w)).height(Length::Fixed(popup_h));
    let value = selected.and_then(|k| options.get(k)).cloned().unwrap_or_default();
    Some(theme::place(ProbeWrap::new(probe, value, list), x, y, Length::Fixed(w), Length::Fixed(popup_h)))
}
