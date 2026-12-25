//! The editor's shared controls: drop-down lists, boxes to type in, and the layers that take clicks and keys.

use super::*;

/// The toolkit's drop-down of a combo box at `at` (x, y, width at 1024 x 768; its lines and selection `combo`, its
/// list's limit `max`), at the editor's scale: from the combo box's left, right under its 19-pixel text box, as wide
/// as the control (a pixel wider than the closed box), a 2 px sunken bevel around a black list, a line every 17 px
/// from 2 px in with its text 3 px in, the selected line pure blue from its top for 16 px and as wide as the list's
/// inside less a pixel, gold text in the screen font (`gU531938`). As `UIComboBox::OpenListBox` it opens above the
/// box when it does not fit below and there is more room above, never taller than the room or the limit; a list
/// longer than that shows its first lines. Probed as `combo_popup` with the selected line; a line's click is
/// `on_select(line)`.
pub fn toolkit_dropdown<'a, M: Clone + 'a, R: UiRenderer + 'static>(
    fonts: &FontCache,
    combo: &ComboSnapshot,
    at: [f32; 3],
    max: f32,
    (sx, sy): (f32, f32),
    on_select: impl Fn(usize) -> M,
) -> Element<'a, M, R> {
    let [cx, cy, cw] = at;
    let (top, height) = dropdown_rect(cy, combo.lines.len(), max);
    let shown = ((height - 2.0 * LIST_BORDER - 2.0) / LIST_LINE_PITCH).floor().max(0.0) as usize;
    let gold = Color::from_rgb8(255, 248, 32);
    let text_layout =
        TextLayout { fonts, window_height: sy * theme::DESIGN.height, designed_height: theme::DESIGN.height };
    let font = text_layout.font(ControlFont::global(FONT_ARIAL14), Rectangle::default(), 0.0);
    let mut layers: Vec<Element<'a, M, R>> = vec![BevelRect::new(Color::BLACK, LIST_BORDER * sy, false).into()];
    for (i, line) in combo.lines.iter().enumerate().take(shown) {
        let line_top = LIST_BORDER + i as f32 * LIST_LINE_PITCH;
        let mut item = Stack::new();
        if combo.selected == Some(i) {
            item = item.push(
                container(Space::new())
                    .width(Length::Fixed((cw - 2.0 * LIST_BORDER - 1.0) * sx))
                    .height(Length::Fixed((LIST_LINE_PITCH - 1.0) * sy))
                    .style(|_| container::Style { background: Some(LIST_SELECTION.into()), ..Default::default() }),
            );
        }
        if let Some(f) = &font {
            // `UILBString::DrawTextA`: the line at the list's inset (its border and a pixel); the item starts at the
            // border, and the placed text stands a pixel right of and below its origin (measured: the glyphs' first
            // column at x 623 and the line's top at y 152 for the list at 620, 149)
            let glyphs = super::super::toolkit_text::list_row(f, line, -1.0, 0);
            item = item.push(f.text(glyphs, gold).width(Length::Fill).height(Length::Fill));
        }
        let item = button(item.width(Length::Fill).height(Length::Fill))
            .on_press(on_select(i))
            .padding(0)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(|_, _| button::Style { background: None, ..button::Style::default() });
        layers.push(theme::place(
            item,
            LIST_BORDER * sx,
            line_top * sy,
            Length::Fixed((cw - 2.0 * LIST_BORDER - 1.0) * sx),
            Length::Fixed(LIST_LINE_PITCH * sy),
        ));
    }
    let list = Stack::with_children(layers).width(Length::Fixed(cw * sx)).height(Length::Fixed(height * sy));
    let selected = combo.selected.and_then(|i| combo.lines.get(i)).cloned().unwrap_or_default();
    let list = ProbeWrap::new("combo_popup", selected, list);
    theme::place(list, cx * sx, top * sy, Length::Fixed(cw * sx), Length::Fixed(height * sy))
}

/// A click anywhere outside an open drop-down: it only closes it (the toolkit's list takes that click).
pub fn dropdown_click_catcher<'a, M: Clone + 'a, R: UiRenderer + 'a>(close: M) -> Element<'a, M, R> {
    button(Space::new().width(Length::Fill).height(Length::Fill))
        .padding(0)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(|_, _| button::Style { background: None, ..button::Style::default() })
        .on_press(close)
        .into()
}

/// `content` with the pointer's moves reported in design pixels (the toolkit form's mouse location: its controls'
/// mouse-over and its help label follow the pointer as on the toolkit's screen).
pub(in crate::iced_ui) fn pointer_layer<'a, M: Clone + 'a, R: UiRenderer + 'static>(
    content: Element<'a, M, R>,
    scale: (f32, f32),
    moved: impl Fn(i32, i32) -> M + 'a,
) -> Element<'a, M, R> {
    mouse_area(content)
        .on_move(move |p| {
            let d = slider::design_point(p, scale);
            moved(d.x as i32, d.y as i32)
        })
        .into()
}

/// `shown` made a click target (a toolkit control the click goes to), probed as `key` with `label`.
pub(super) fn clickable<'a, R: UiRenderer + 'a>(
    key: &'static str,
    label: &str,
    shown: Element<'a, Message, R>,
    message: Message,
) -> Element<'a, Message, R> {
    let b = button(shown)
        .padding(0)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(|_, _| button::Style { background: None, border: Border::default(), ..button::Style::default() })
        .on_press(message);
    ProbeWrap::new(key, label.to_string(), b).into()
}

pub(super) fn place_rect<'a, M: 'a, R: UiRenderer + 'a>(
    rect: Rectangle,
    content: impl Into<Element<'a, M, R>>,
) -> Element<'a, M, R> {
    theme::place(content, rect.x, rect.y, Length::Fixed(rect.width), Length::Fixed(rect.height))
}

/// A closed combo box as the toolkit draws it: its text box (the box's background under the toolkit's 2-pixel sunken
/// border, cut at the corners as it draws it: [`border::ToolkitBorder`]) with the line `text` in it, then its
/// 19-pixel arrow button.
pub(in crate::iced_ui) fn closed_combo<'a, M: 'a, R: UiRenderer + 'static>(
    text: Element<'a, M, R>,
    background: Color,
    arrow: &iced_core::image::Handle,
    (sx, sy): (f32, f32),
) -> Element<'a, M, R> {
    let text_box = Stack::with_children(vec![
        border::ToolkitBorder::new(background, 2, true, (sx, sy)).into(),
        container(text).padding(2.0).width(Length::Fill).height(Length::Fill).into(),
    ])
    .width(Length::Fill)
    .height(Length::Fill);
    row![
        text_box,
        image::Image::new(arrow.clone())
            .width(Length::Fixed(19.0 * sx))
            .height(Length::Fixed(19.0 * sy))
            .content_fit(ContentFit::Fill),
    ]
    .spacing(0.0)
    .align_y(alignment::Vertical::Center)
    .into()
}

/// A closed combo box `shown` made a button: a click opens its drop-down (`UIComboBox::MouseLButtonDown`). Probed as
/// `key` with its shown line.
pub(super) fn combo_button<'a, R: UiRenderer + 'a>(
    key: &'static str,
    combo: Combo,
    value: &'a str,
    shown: Element<'a, Message, R>,
) -> Element<'a, Message, R> {
    let b = button(shown)
        .padding(0)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(|_, _| button::Style { background: None, border: Border::default(), ..button::Style::default() })
        .on_press(Message::ToggleCombo(combo));
    ProbeWrap::new(key, value.to_string(), b).into()
}

/// An edit cell: the box `shown` (its text laid out the toolkit's way) under a text input that takes the typing. The
/// input draws nothing of its own, so the cell looks as the toolkit's edit box does; each change goes to the
/// toolkit's box ([`Message::EditCell`]).
pub(super) fn edit_cell<'a, R: UiRenderer + 'a>(
    shown: Element<'a, Message, R>,
    cell: Cell,
    value: &'a str,
    size: f32,
) -> Element<'a, Message, R> {
    let input = text_input("", value)
        .on_input(move |text| Message::EditCell(cell, text))
        .size(size)
        .padding(0)
        .width(Length::Fill)
        .style(|_, _| text_input::Style {
            background: Color::TRANSPARENT.into(),
            border: Border::default(),
            icon: Color::TRANSPARENT,
            placeholder: Color::TRANSPARENT,
            value: Color::TRANSPARENT,
            selection: Color::TRANSPARENT,
        });
    let input = container(input).width(Length::Fill).height(Length::Fill).center_y(Length::Fill);
    Stack::with_children(vec![shown, input.into()]).width(Length::Fill).height(Length::Fill).into()
}

/// An edit box: the box `shown` (its text laid out the toolkit's way) under a text input as high as the box
/// (`height`, logical pixels) that takes the typing. The input draws nothing of its own; each change goes to the
/// toolkit's box ([`Message::EditCell`]) and Enter to its Enter ([`Message::SubmitText`]).
pub(super) fn edit_box<'a, R: UiRenderer + 'a>(
    shown: Element<'a, Message, R>,
    field: TextField,
    value: &'a str,
    size: f32,
    height: f32,
) -> Element<'a, Message, R> {
    let edit = move |text| Message::EditCell(Cell::Text(field), text);
    typing_layer(shown, value, size, height, edit, Some(Message::SubmitText(field)))
}

/// A toolkit edit box drawn by `shown` with a text input over it that takes the typing: transparent (no background,
/// text, caret or selection of its own: the box shows the toolkit's text), as high as the box (`height`, logical
/// pixels) so a click anywhere in it focuses it; each change is `on_input(text)`, Enter `on_submit`.
pub fn typing_layer<'a, M: Clone + 'a, R: UiRenderer + 'a>(
    shown: Element<'a, M, R>,
    value: &str,
    size: f32,
    height: f32,
    on_input: impl Fn(String) -> M + 'a,
    on_submit: Option<M>,
) -> Element<'a, M, R> {
    let pad = ((height - size * 1.3) * 0.5).max(0.0);
    let mut input = text_input("", value)
        .on_input(on_input)
        .size(size)
        .padding(iced_core::Padding { top: pad, bottom: pad, left: 0.0, right: 0.0 })
        .width(Length::Fill)
        .style(|_, _| text_input::Style {
            background: Color::TRANSPARENT.into(),
            border: Border::default(),
            icon: Color::TRANSPARENT,
            placeholder: Color::TRANSPARENT,
            value: Color::TRANSPARENT,
            selection: Color::TRANSPARENT,
        });
    if let Some(m) = on_submit {
        input = input.on_submit(m);
    }
    let input = container(input).width(Length::Fill).height(Length::Fill).center_y(Length::Fill);
    Stack::with_children(vec![shown, input.into()]).width(Length::Fill).height(Length::Fill).into()
}
