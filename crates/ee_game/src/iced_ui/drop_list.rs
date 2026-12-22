//! The toolkit's combo box drop-down (UIComboBox's list, a UILBString), shared by the screens whose boxes open one
//! (Random Map Setup's, and port: Diplomacy's computer menu).

use ee_iced::{BevelRect, Element, ProbeWrap, UiRenderer};
use iced_core::layout::{self, Layout};
use iced_core::widget::{Tree, Widget};
use iced_core::{mouse, renderer, Color, Event, Length, Rectangle, Shell, Size};
use iced_widget::{button, column, scrollable, Space, Stack};

use super::theme::{self, DESIGN};
use super::toolkit_text::{ControlFont, TextLayout};

/// The drop-down at 1024 x 768 (measured): its line pitch, its sunken bevel, the lines it shows before scrolling, and
/// the selection's colour.
pub(crate) const LIST_LINE_PITCH: f32 = 17.0;
pub(crate) const LIST_BEVEL: f32 = 2.0;
pub(crate) const LIST_MAX_LINES: usize = 10;
const LIST_SELECTION: Color = Color::from_rgb(0.0, 0.0, 1.0);

/// A row's highlight follows the pointer; the saved choice is the fallback outside the list.
/// The scrollable passes its translated clip and cursor to rows, so use that clip for long lists.
struct ListHighlight {
    selected: bool,
    menu: Rectangle,
    scrolling: bool,
    gap: f32,
}

impl<M, R: UiRenderer> Widget<M, iced_core::Theme, R> for ListHighlight {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(&mut self, _tree: &mut Tree, _renderer: &R, limits: &layout::Limits) -> layout::Node {
        layout::Node::new(limits.resolve(Length::Fill, Length::Fill, Size::ZERO))
    }

    fn update(
        &mut self,
        _tree: &mut Tree,
        event: &Event,
        _layout: Layout<'_>,
        _cursor: mouse::Cursor,
        _renderer: &R,
        _clipboard: &mut dyn iced_core::Clipboard,
        shell: &mut Shell<'_, M>,
        _viewport: &Rectangle,
    ) {
        if matches!(event, Event::Mouse(mouse::Event::CursorMoved { .. })) {
            shell.request_redraw();
        }
    }

    fn draw(
        &self,
        _tree: &Tree,
        renderer: &mut R,
        _theme: &iced_core::Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let row = layout.bounds();
        let menu = if self.scrolling { *viewport } else { self.menu };
        if cursor.is_over(row) || (self.selected && !cursor.is_over(menu)) {
            renderer.fill_quad(
                renderer::Quad {
                    bounds: Rectangle { height: (row.height - self.gap).max(0.0), ..row },
                    ..Default::default()
                },
                LIST_SELECTION,
            );
        }
    }
}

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
        let item = Stack::new().push(Element::new(ListHighlight {
            selected: Some(idx) == selected,
            menu: Rectangle { x, y, width: w, height: popup_h },
            scrolling: shown < options.len(),
            gap: sy,
        }));
        let item = button(item.push(label).width(Length::Fill).height(Length::Fill))
            .on_press(on_select(idx))
            .padding(0)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(|_theme, _status| button::Style { background: None, ..Default::default() });
        scroll_rows.push(item.height(Length::Fixed(line)).into());
    }
    // Keep the bevel fixed around a long list. The whole column is in the options' order so a scrolled click still
    // sends the option's index (for instance, 19 for twenty starting citizens).
    // Keep short lists in one column too: sibling Stack layers hide the cursor from lower rows, which would
    // otherwise make the selected row keep its fallback highlight while a later row is hovered.
    let rows = column(scroll_rows).width(Length::Fill);
    let list: Element<'a, M, R> = if shown < options.len() {
        scrollable(rows).width(Length::Fill).height(Length::Fill).into()
    } else {
        rows.into()
    };
    layers.push(theme::place(list, sy, border, Length::Fixed(w - border - sy), Length::Fixed(shown as f32 * line)));
    let list = Stack::with_children(layers).width(Length::Fixed(w)).height(Length::Fixed(popup_h));
    let value = selected.and_then(|k| options.get(k)).cloned().unwrap_or_default();
    Some(theme::place(ProbeWrap::new(probe, value, list), x, y, Length::Fixed(w), Length::Fixed(popup_h)))
}

#[cfg(test)]
mod tests {
    use super::super::toolkit_text::{FontCache, FontScale};
    use super::*;
    use iced_core::renderer::Headless;
    use iced_core::{clipboard, Font, Pixels, Point, Theme};
    use iced_test::runtime as iced_runtime;

    type Cpu = iced_tiny_skia::Renderer;

    fn pixels(
        ui: &mut iced_runtime::UserInterface<'_, usize, Theme, Cpu>,
        renderer: &mut Cpu,
        size: Size,
        cursor: mouse::Cursor,
    ) -> Vec<u8> {
        ui.draw(renderer, &Theme::Dark, &renderer::Style { text_color: Color::WHITE }, cursor);
        renderer.screenshot(Size::new(size.width as u32, size.height as u32), 1.0, Color::BLACK)
    }

    fn blue(pixels: &[u8], point: Point) -> bool {
        let index = (point.y as usize * 1024 + point.x as usize) * 4;
        pixels[index..index + 4] == [0, 0, 255, 255]
    }

    #[test]
    fn pointer_replaces_the_selected_highlight_at_both_line_pitches_without_selecting() {
        for (height, line) in [(768.0, LIST_LINE_PITCH), (1080.0, 24.0)] {
            let size = Size::new(1024.0, height);
            let sy = height / DESIGN.height;
            let rect = Rectangle { x: 50.0, y: 50.0, width: 150.0, height: 20.0 };
            let fonts = FontCache::default();
            let layout = TextLayout { fonts: &fonts, window_height: height, designed_height: DESIGN.height };
            let options = vec![String::new(); 3];
            let popup = drop_list_pitched::<_, Cpu>(
                rect,
                size,
                &options,
                Some(0),
                &layout,
                ControlFont::tahoma(13, false, FontScale::Table),
                line,
                "test",
                |i| i,
            )
            .unwrap();
            let mut renderer = Cpu::new(Font::DEFAULT, Pixels(13.0));
            let mut ui = iced_runtime::UserInterface::build(popup, size, Default::default(), &mut renderer);
            let row =
                |index: usize| Point::new(180.0, rect.y + rect.height + LIST_BEVEL * sy + (index as f32 + 0.5) * line);
            let before = pixels(&mut ui, &mut renderer, size, mouse::Cursor::Unavailable);
            assert!(blue(&before, row(0)));
            assert!(!blue(&before, row(1)));
            let mut messages = Vec::new();
            for index in [2, 1, 0] {
                let cursor = mouse::Cursor::Available(row(index));
                ui.update(
                    &[Event::Mouse(mouse::Event::CursorMoved { position: row(index) })],
                    cursor,
                    &mut renderer,
                    &mut clipboard::Null,
                    &mut messages,
                );
                let hovered = pixels(&mut ui, &mut renderer, size, cursor);
                for other in 0..3 {
                    assert_eq!(blue(&hovered, row(other)), other == index, "only row {index}, pitch {line}");
                }
            }
            assert!(messages.is_empty(), "hover must not select an AI or game option");
            let after = pixels(&mut ui, &mut renderer, size, mouse::Cursor::Available(Point::ORIGIN));
            assert!(blue(&after, row(0)));
            assert!(!blue(&after, row(1)));
            ui.update(
                &[
                    Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
                    Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
                ],
                mouse::Cursor::Available(row(2)),
                &mut renderer,
                &mut clipboard::Null,
                &mut messages,
            );
            assert_eq!(messages, [2]);
        }
    }

    #[test]
    fn scrolled_list_highlights_only_the_visible_hovered_row_and_keeps_its_index() {
        let size = Size::new(1024.0, 768.0);
        let rect = Rectangle { x: 50.0, y: 50.0, width: 150.0, height: 20.0 };
        let fonts = FontCache::default();
        let layout = TextLayout { fonts: &fonts, window_height: size.height, designed_height: DESIGN.height };
        let popup = drop_list::<_, Cpu>(
            rect,
            size,
            &vec![String::new(); 20],
            Some(19),
            &layout,
            ControlFont::tahoma(13, false, FontScale::Table),
            "test",
            |i| i,
        )
        .unwrap();
        let mut renderer = Cpu::new(Font::DEFAULT, Pixels(13.0));
        let mut ui = iced_runtime::UserInterface::build(popup, size, Default::default(), &mut renderer);
        let row = |i: usize| Point::new(180.0, 72.0 + (i as f32 + 0.5) * LIST_LINE_PITCH);
        let cursor = mouse::Cursor::Available(row(0));
        let mut messages = Vec::new();
        ui.update(
            &[Event::Mouse(mouse::Event::WheelScrolled { delta: mouse::ScrollDelta::Lines { x: 0.0, y: -20.0 } })],
            cursor,
            &mut renderer,
            &mut clipboard::Null,
            &mut messages,
        );
        let hovered = pixels(&mut ui, &mut renderer, size, cursor);
        assert!(blue(&hovered, row(0)));
        assert!(!blue(&hovered, row(9)), "selected row 19 must not stay blue under another hovered row");
        assert!(messages.is_empty());
        ui.update(
            &[
                Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
                Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
            ],
            mouse::Cursor::Available(row(9)),
            &mut renderer,
            &mut clipboard::Null,
            &mut messages,
        );
        assert_eq!(messages, [19]);
    }
}
