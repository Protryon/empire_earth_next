//! The drop-down list and the box it opens from.

use super::*;

/// Interactive lobby combo box cell (dark/translucent bordered field + `ComboButton.png` dropdown button).
pub struct LobbyCombo<M> {
    combo_btn: LobbySimpleFrames,
    label: String,
    text_size: f32,
    sx: f32,
    show_button: bool,
    on_press: Option<M>,
    /// the text in the lobby's font (`lobby_screens::fonts::lobby_label`) and its size, drawn instead of `label`
    placed: Option<(ee_iced::PlacedText, Size)>,
    /// Drop-down list entries `(label, message)` and the currently selected index. When non-empty and editable
    /// (`on_press.is_some()`), clicking opens the drop-down list instead of firing `on_press`.
    list: Vec<(String, M)>,
    selected: Option<usize>,
}

/// A lobby combo box's interactive state.
#[derive(Default)]
struct ComboState {
    pressed: bool,
    open: bool,
    just_opened: bool,
    hovered_item: Option<usize>,
    scroll_offset: usize,
}

impl<M> LobbyCombo<M> {
    pub fn new(
        combo_btn: LobbySimpleFrames,
        label: impl Into<String>,
        text_size: f32,
        sx: f32,
        _sy: f32,
        show_button: bool,
    ) -> Self {
        LobbyCombo {
            combo_btn,
            label: label.into(),
            text_size,
            sx,
            show_button,
            on_press: None,
            placed: None,
            list: Vec::new(),
            selected: None,
        }
    }

    /// Draws the text in the lobby's `font` (`lobby_screens::fonts::lobby_label`), centred on the box's height.
    pub fn lobby_font(mut self, cache: &FontCache, font: LobbyFont, scale: f32) -> Self {
        self.text_size = font.px(scale) as f32;
        self.placed = super::super::fonts::lobby_label(cache, font, scale, &self.label, TEXT_NORMAL);
        self
    }

    pub fn on_press_maybe(mut self, msg: Option<M>) -> Self {
        self.on_press = msg;
        self
    }

    /// Supplies drop-down list choices `(label, message)` and the currently selected index.
    /// When editable (`on_press.is_some()`) and non-empty, clicking opens the list instead of cycling.
    pub fn list(mut self, lines: Vec<(String, M)>, selected: Option<usize>) -> Self {
        self.list = lines;
        self.selected = selected;
        self
    }

    fn has_list(&self) -> bool {
        self.on_press.is_some() && !self.list.is_empty()
    }
}

impl<M: Clone, R: UiRenderer> Widget<M, iced_core::Theme, R> for LobbyCombo<M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<ComboState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(ComboState::default())
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(&mut self, _tree: &mut Tree, _renderer: &R, limits: &layout::Limits) -> layout::Node {
        layout::Node::new(limits.resolve(Length::Fill, Length::Fill, Size::ZERO))
    }

    fn operate(
        &mut self,
        _tree: &mut Tree,
        layout: Layout<'_>,
        _renderer: &R,
        operation: &mut dyn iced_core::widget::Operation,
    ) {
        operation.text(None, layout.bounds(), &self.label);
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &R,
        _clipboard: &mut dyn iced_core::Clipboard,
        shell: &mut Shell<'_, M>,
        _viewport: &Rectangle,
    ) {
        if self.on_press.is_none() {
            return;
        }
        let state = tree.state.downcast_mut::<ComboState>();
        if self.has_list() {
            if let Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) = event {
                if cursor.is_over(layout.bounds()) {
                    state.open = !state.open;
                    if state.open {
                        state.just_opened = true;
                        state.hovered_item = self.selected;
                    }
                    shell.capture_event();
                    shell.request_redraw();
                }
            }
            return;
        }
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) if cursor.is_over(layout.bounds()) => {
                state.pressed = true;
                shell.capture_event();
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) if state.pressed => {
                state.pressed = false;
                if cursor.is_over(layout.bounds()) {
                    if let Some(msg) = &self.on_press {
                        shell.publish(msg.clone());
                    }
                }
                shell.capture_event();
            }
            _ => {}
        }
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut R,
        _theme: &iced_core::Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let b = layout.bounds();
        let Some(clip) = b.intersection(viewport) else { return };
        let state = tree.state.downcast_ref::<ComboState>();
        let hovered = self.on_press.is_some() && cursor.is_over(b);
        let btn_w = if self.show_button { (18.0 * self.sx).round().min(b.width * 0.5) } else { 0.0 };
        let box_rect =
            Rectangle { x: b.x.round(), y: b.y.round(), width: (b.width - btn_w).max(1.0), height: b.height.round() };

        let quad = |x: f32, y: f32, qw: f32, qh: f32| renderer::Quad {
            bounds: Rectangle { x, y, width: qw, height: qh },
            border: Border::default(),
            shadow: Default::default(),
            snap: false,
        };
        let (bx, by, bw, bh) = (box_rect.x, box_rect.y, box_rect.width, box_rect.height);
        renderer.fill_quad(quad(bx, by, bw, bh), Background::Color(Color::BLACK));
        // 2px sunken 3D bevel (`BORDER_DARK` / `BORDER_SHADOW` top-left, `BORDER_FACE` / `BORDER_LIGHT` bottom-right)
        renderer.fill_quad(quad(bx, by, bw, 1.0), Background::Color(BORDER_DARK));
        renderer.fill_quad(quad(bx, by, 1.0, bh), Background::Color(BORDER_DARK));
        renderer.fill_quad(quad(bx, by + bh - 1.0, bw, 1.0), Background::Color(BORDER_LIGHT));
        renderer.fill_quad(quad(bx + bw - 1.0, by, 1.0, bh), Background::Color(BORDER_LIGHT));
        if bw > 2.0 && bh > 2.0 {
            renderer.fill_quad(quad(bx + 1.0, by + 1.0, bw - 2.0, 1.0), Background::Color(BORDER_SHADOW));
            renderer.fill_quad(quad(bx + 1.0, by + 1.0, 1.0, bh - 2.0), Background::Color(BORDER_SHADOW));
            renderer.fill_quad(quad(bx + 1.0, by + bh - 2.0, bw - 2.0, 1.0), Background::Color(BORDER_FACE));
            renderer.fill_quad(quad(bx + bw - 2.0, by + 1.0, 1.0, bh - 2.0), Background::Color(BORDER_FACE));
        }

        let pad_x = (4.0 * self.sx).round();
        if let Some((placed, size)) = &self.placed {
            let origin = Point::new(box_rect.x + pad_x, (box_rect.y + (box_rect.height - size.height) / 2.0).floor());
            let text_clip = Rectangle { width: (box_rect.width - pad_x).max(0.0), ..box_rect }.intersection(&clip);
            if let Some(text_clip) = text_clip {
                placed.draw_at(renderer, origin, TEXT_NORMAL, text_clip);
            }
        } else {
            renderer.fill_text(
                text::Text {
                    content: self.label.clone(),
                    bounds: Size::new((box_rect.width - pad_x * 2.0).max(1.0), box_rect.height.max(1.0)),
                    size: Pixels(self.text_size.max(8.0)),
                    line_height: text::LineHeight::Relative(1.05),
                    font: theme::sans(iced_core::font::Weight::Normal),
                    align_x: text::Alignment::Left,
                    align_y: alignment::Vertical::Center,
                    shaping: text::Shaping::Advanced,
                    wrapping: text::Wrapping::None,
                },
                Point::new(box_rect.x + pad_x, box_rect.center_y() - 0.5),
                TEXT_NORMAL,
                clip,
            );
        }

        if self.show_button && btn_w > 0.0 {
            let btn_rect =
                Rectangle { x: box_rect.x + box_rect.width, y: box_rect.y, width: btn_w, height: box_rect.height };
            let idx = if state.pressed || state.open {
                1
            } else if hovered {
                3
            } else {
                0
            };
            if btn_rect.width.round() == 18.0 && btn_rect.height.round() == 23.0 {
                let pic = image::Image::new(self.combo_btn.baked_18x23[idx].clone())
                    .filter_method(image::FilterMethod::Nearest)
                    .snap(true);
                renderer.draw_image(pic, btn_rect, clip);
            } else if btn_rect.width.round() == 18.0 && btn_rect.height.round() == 21.0 {
                let pic = image::Image::new(self.combo_btn.baked_18x21[idx].clone())
                    .filter_method(image::FilterMethod::Nearest)
                    .snap(true);
                renderer.draw_image(pic, btn_rect, clip);
            } else {
                self.combo_btn.slices[idx].draw(renderer, btn_rect, 1.0, 1.0, &clip);
            }
        }
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        _renderer: &R,
        viewport: &Rectangle,
        translation: iced_core::Vector,
    ) -> Option<iced_core::overlay::Element<'b, M, iced_core::Theme, R>> {
        let state = tree.state.downcast_mut::<ComboState>();
        if !state.open || !self.has_list() {
            return None;
        }
        let combo = layout.bounds() + translation;
        let line = combo.height.round().max(12.0);
        let total = self.list.len();
        let total_height = line * total as f32 + 2.0;
        let space_below = ((viewport.y + viewport.height) - (combo.y + combo.height)).max(0.0);
        let space_above = (combo.y - viewport.y).max(0.0);
        let (y, visible) = if total_height <= space_below {
            (combo.y + combo.height, total)
        } else if total_height <= space_above {
            (combo.y - total_height, total)
        } else if space_below >= space_above {
            let vis = (((space_below - 2.0) / line).floor().max(1.0) as usize).min(total);
            (combo.y + combo.height, vis)
        } else {
            let vis = (((space_above - 2.0) / line).floor().max(1.0) as usize).min(total);
            let h = line * vis as f32 + 2.0;
            ((combo.y - h).max(viewport.y), vis)
        };
        let max_offset = total.saturating_sub(visible);
        if state.just_opened {
            state.just_opened = false;
            state.scroll_offset = match self.selected {
                Some(sel) if sel >= visible => sel.saturating_sub(visible / 2).min(max_offset),
                _ => 0,
            };
        } else if state.scroll_offset > max_offset {
            state.scroll_offset = max_offset;
        }
        let height = line * visible as f32 + 2.0;
        let x = combo.x.clamp(viewport.x, (viewport.x + viewport.width - combo.width).max(viewport.x));
        let bounds = Rectangle { x, y, width: combo.width, height };
        Some(iced_core::overlay::Element::new(Box::new(ComboList {
            state,
            lines: &self.list,
            selected: self.selected,
            text_size: self.text_size,
            pad_x: (4.0 * self.sx).round(),
            combo,
            bounds,
            line,
            visible,
        })))
    }
}

impl<'a, M: Clone + 'a, R: UiRenderer + 'a> From<LobbyCombo<M>> for Element<'a, M, R> {
    fn from(w: LobbyCombo<M>) -> Self {
        Element::new(w)
    }
}

/// A lobby combo box's open drop-down list: black, framed in the lobby's bevel colour, one row per choice,
/// scrollable via mouse wheel when taller than the available viewport space.
struct ComboList<'a, M> {
    state: &'a mut ComboState,
    lines: &'a [(String, M)],
    selected: Option<usize>,
    text_size: f32,
    pad_x: f32,
    /// The combo box itself: clicking it closes the list without re-opening it.
    combo: Rectangle,
    bounds: Rectangle,
    line: f32,
    visible: usize,
}

impl<M> ComboList<'_, M> {
    fn max_offset(&self) -> usize {
        self.lines.len().saturating_sub(self.visible)
    }

    fn line_at(&self, layout: Layout<'_>, cursor: mouse::Cursor) -> Option<usize> {
        let at = cursor.position_in(layout.bounds())?;
        let row = ((at.y - 1.0).max(0.0) / self.line) as usize;
        if row >= self.visible {
            return None;
        }
        let index = self.state.scroll_offset.min(self.max_offset()) + row;
        (index < self.lines.len()).then_some(index)
    }

    fn keep_in_view(&mut self, index: usize) {
        let max_off = self.max_offset();
        if index < self.state.scroll_offset {
            self.state.scroll_offset = index;
        } else if index >= self.state.scroll_offset + self.visible {
            self.state.scroll_offset = (index + 1).saturating_sub(self.visible).min(max_off);
        }
    }
}

impl<M: Clone, R: UiRenderer> iced_core::overlay::Overlay<M, iced_core::Theme, R> for ComboList<'_, M> {
    fn layout(&mut self, _renderer: &R, _bounds: Size) -> layout::Node {
        layout::Node::new(self.bounds.size()).move_to(self.bounds.position())
    }

    fn update(
        &mut self,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &R,
        _clipboard: &mut dyn iced_core::Clipboard,
        shell: &mut Shell<'_, M>,
    ) {
        match event {
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                let hovered = self.line_at(layout, cursor);
                if hovered != self.state.hovered_item {
                    self.state.hovered_item = hovered;
                    shell.request_redraw();
                }
            }
            Event::Mouse(mouse::Event::WheelScrolled { delta }) if self.visible < self.lines.len() => {
                if cursor.is_over(layout.bounds()) {
                    let y = match *delta {
                        mouse::ScrollDelta::Lines { y, .. } | mouse::ScrollDelta::Pixels { y, .. } => y,
                    };
                    let step: isize = if y > 0.0 {
                        -1
                    } else if y < 0.0 {
                        1
                    } else {
                        0
                    };
                    if step != 0 {
                        let max_off = self.max_offset() as isize;
                        self.state.scroll_offset =
                            (self.state.scroll_offset as isize + step).clamp(0, max_off) as usize;
                        self.state.hovered_item = self.line_at(layout, cursor);
                        shell.capture_event();
                        shell.request_redraw();
                    }
                }
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                if let Some(index) = self.line_at(layout, cursor) {
                    if self.selected != Some(index) {
                        shell.publish(self.lines[index].1.clone());
                    }
                    shell.capture_event();
                } else if cursor.is_over(self.combo) {
                    shell.capture_event();
                }
                self.state.open = false;
                shell.request_redraw();
            }
            Event::Mouse(mouse::Event::ButtonPressed(_)) => {
                self.state.open = false;
                shell.request_redraw();
            }
            Event::Keyboard(iced_core::keyboard::Event::KeyPressed { key, .. }) => {
                use iced_core::keyboard::key::Named;
                match key {
                    iced_core::keyboard::Key::Named(Named::Escape) => {
                        self.state.open = false;
                        shell.capture_event();
                        shell.request_redraw();
                    }
                    iced_core::keyboard::Key::Named(Named::ArrowDown) if !self.lines.is_empty() => {
                        let next =
                            self.state.hovered_item.or(self.selected).map_or(0, |i| (i + 1).min(self.lines.len() - 1));
                        self.state.hovered_item = Some(next);
                        self.keep_in_view(next);
                        shell.capture_event();
                        shell.request_redraw();
                    }
                    iced_core::keyboard::Key::Named(Named::ArrowUp) if !self.lines.is_empty() => {
                        let prev = self.state.hovered_item.or(self.selected).map_or(0, |i| i.saturating_sub(1));
                        self.state.hovered_item = Some(prev);
                        self.keep_in_view(prev);
                        shell.capture_event();
                        shell.request_redraw();
                    }
                    iced_core::keyboard::Key::Named(Named::Enter) => {
                        if let Some(index) = self.state.hovered_item.or(self.selected) {
                            if index < self.lines.len() && self.selected != Some(index) {
                                shell.publish(self.lines[index].1.clone());
                            }
                        }
                        self.state.open = false;
                        shell.capture_event();
                        shell.request_redraw();
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }

    fn mouse_interaction(&self, layout: Layout<'_>, cursor: mouse::Cursor, _renderer: &R) -> mouse::Interaction {
        if cursor.is_over(layout.bounds()) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::None
        }
    }

    fn draw(
        &self,
        renderer: &mut R,
        _theme: &iced_core::Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
    ) {
        let b = layout.bounds();
        renderer.fill_quad(
            renderer::Quad {
                bounds: b,
                border: Border { color: BORDER_LIGHT, width: 1.0, radius: 0.0.into() },
                ..renderer::Quad::default()
            },
            Background::Color(Color::BLACK),
        );
        let scrollable = self.visible < self.lines.len();
        let bar_w = if scrollable { 4.0 } else { 0.0 };
        let start = self.state.scroll_offset.min(self.max_offset());
        let end = (start + self.visible).min(self.lines.len());
        // Mouse movement, scrolling and arrow keys all update the row Enter will select.
        let hovered = self.state.hovered_item.or(self.selected);
        for (vis_idx, i) in (start..end).enumerate() {
            let text = &self.lines[i].0;
            let row = Rectangle {
                x: b.x + 1.0,
                y: b.y + 1.0 + vis_idx as f32 * self.line,
                width: (b.width - 2.0 - bar_w).max(0.0),
                height: self.line,
            };
            let lit = hovered == Some(i);
            if lit {
                renderer.fill_quad(
                    renderer::Quad { bounds: row, ..renderer::Quad::default() },
                    Background::Color(HILIGHT_BG),
                );
            }
            renderer.fill_text(
                text::Text {
                    content: text.clone(),
                    bounds: Size::new((row.width - self.pad_x * 2.0).max(1.0), row.height),
                    size: Pixels(self.text_size.max(8.0)),
                    line_height: text::LineHeight::Relative(1.05),
                    font: theme::sans(iced_core::font::Weight::Normal),
                    align_x: text::Alignment::Left,
                    align_y: alignment::Vertical::Center,
                    shaping: text::Shaping::Advanced,
                    wrapping: text::Wrapping::None,
                },
                Point::new(row.x + self.pad_x, row.center_y() - 0.5),
                if lit { TEXT_ACTIVE } else { TEXT_NORMAL },
                b,
            );
        }
        if scrollable {
            let track_h = (b.height - 2.0).max(1.0);
            let thumb_h = ((self.visible as f32 / self.lines.len() as f32) * track_h).max(12.0).min(track_h);
            let max_off = self.max_offset().max(1) as f32;
            let thumb_y = b.y + 1.0 + (start as f32 / max_off) * (track_h - thumb_h);
            let thumb = Rectangle { x: b.x + b.width - bar_w - 1.0, y: thumb_y, width: bar_w, height: thumb_h };
            renderer.fill_quad(
                renderer::Quad { bounds: thumb, ..renderer::Quad::default() },
                Background::Color(BORDER_SHADOW),
            );
        }
    }
}
