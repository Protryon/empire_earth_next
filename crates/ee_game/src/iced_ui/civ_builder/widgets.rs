//! The forms' own widgets: the scroll bar, the part of a list in view, clipped text and the layer under a dialog.

use super::*;

#[derive(Default)]
struct ScrollbarState {
    dragging: bool,
    drag_offset: f32,
}

/// Interactive vertical `UIScrollBar` widget: up/down arrows (1-row step), track page-up/page-down,
/// thumb drag, and wheel scrolling.
pub(super) struct ToolkitScrollbar {
    pub(super) list: ScrollList,
    pub(super) probe_key: &'static str,
    pub(super) up_icon: core_image::Handle,
    pub(super) down_icon: core_image::Handle,
    pub(super) thumb_icon: core_image::Handle,
    pub(super) track_bg: Color,
    pub(super) track_border: Option<Color>,
    pub(super) total_rows: usize,
    pub(super) visible_rows: usize,
    pub(super) scroll_offset: usize,
    pub(super) row_height: f32,
    pub(super) interactive: bool,
}

impl<R: UiRenderer> Widget<Message, iced_core::Theme, R> for ToolkitScrollbar {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<ScrollbarState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(ScrollbarState::default())
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fixed(SCROLL_BAR_WIDTH), Length::Fill)
    }

    fn layout(&mut self, _tree: &mut Tree, _renderer: &R, limits: &layout::Limits) -> layout::Node {
        layout::Node::new(limits.resolve(Length::Fixed(SCROLL_BAR_WIDTH), Length::Fill, Size::ZERO))
    }

    fn operate(&mut self, _tree: &mut Tree, layout: Layout<'_>, _renderer: &R, operation: &mut dyn Operation) {
        if self.interactive {
            let mut tag = ProbeTag { key: self.probe_key, label: String::new() };
            operation.custom(None, layout.bounds(), &mut tag);
        }
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &R,
        _clipboard: &mut dyn iced_core::Clipboard,
        shell: &mut Shell<'_, Message>,
        _viewport: &Rectangle,
    ) {
        if !self.interactive {
            return;
        }
        let state = tree.state.downcast_mut::<ScrollbarState>();
        let bounds = layout.bounds();
        let geom = ScrollGeometry::compute(
            bounds.height,
            ScrollRange {
                total_rows: self.total_rows,
                visible_rows: self.visible_rows,
                scroll_offset: self.scroll_offset,
            },
        );
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                if let Some(pos) = cursor.position_in(bounds) {
                    if pos.y < SCROLL_BUTTON_SIZE {
                        let next = geom.step_up();
                        if next != geom.scroll_offset {
                            shell.publish(Message::ScrollSet { list: self.list, offset: next });
                        }
                        shell.capture_event();
                    } else if pos.y >= bounds.height - SCROLL_BUTTON_SIZE {
                        let next = geom.step_down();
                        if next != geom.scroll_offset {
                            shell.publish(Message::ScrollSet { list: self.list, offset: next });
                        }
                        shell.capture_event();
                    } else {
                        let rel_y = pos.y - geom.track_top;
                        if rel_y >= geom.thumb_y && rel_y < geom.thumb_y + geom.thumb_height {
                            state.dragging = true;
                            state.drag_offset = rel_y - geom.thumb_y;
                        } else {
                            let next = if rel_y < geom.thumb_y { geom.page_up() } else { geom.page_down() };
                            if next != geom.scroll_offset {
                                shell.publish(Message::ScrollSet { list: self.list, offset: next });
                            }
                        }
                        shell.capture_event();
                    }
                }
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) if state.dragging => {
                if let Some(pos) = cursor.position() {
                    let rel_y = (pos.y - bounds.y) - geom.track_top - state.drag_offset;
                    let next = geom.offset_for_thumb_y(rel_y);
                    if next != geom.scroll_offset {
                        shell.publish(Message::ScrollSet { list: self.list, offset: next });
                    }
                }
                shell.capture_event();
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) if state.dragging => {
                state.dragging = false;
                shell.capture_event();
            }
            Event::Mouse(mouse::Event::WheelScrolled { delta }) if cursor.is_over(bounds) => {
                let d = wheel_delta_rows(*delta, self.row_height);
                if d != 0 {
                    let next = geom.step_by(d);
                    if next != geom.scroll_offset {
                        shell.publish(Message::ScrollSet { list: self.list, offset: next });
                    }
                    shell.capture_event();
                }
            }
            _ => {}
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &R,
    ) -> mouse::Interaction {
        if !self.interactive {
            return mouse::Interaction::None;
        }
        let state = tree.state.downcast_ref::<ScrollbarState>();
        if state.dragging {
            mouse::Interaction::Grabbing
        } else if cursor.is_over(layout.bounds()) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::None
        }
    }

    fn draw(
        &self,
        _tree: &Tree,
        renderer: &mut R,
        _theme: &iced_core::Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let Some(clip) = bounds.intersection(viewport) else {
            return;
        };
        let geom = ScrollGeometry::compute(
            bounds.height,
            ScrollRange {
                total_rows: self.total_rows,
                visible_rows: self.visible_rows,
                scroll_offset: self.scroll_offset,
            },
        );
        let bar_w = bounds.width;
        let btn_h = SCROLL_BUTTON_SIZE.min(bounds.height * 0.5);

        // Track background + optional border
        if geom.track_height > 0.0 {
            let track_rect =
                Rectangle { x: bounds.x, y: bounds.y + geom.track_top, width: bar_w, height: geom.track_height };
            renderer.fill_quad(
                renderer::Quad {
                    bounds: track_rect,
                    border: self
                        .track_border
                        .map(|color| Border { color, width: 1.0, radius: 0.0.into() })
                        .unwrap_or_default(),
                    ..renderer::Quad::default()
                },
                Background::Color(self.track_bg),
            );
        }

        // Up arrow
        let up_rect = Rectangle { x: bounds.x, y: bounds.y, width: bar_w, height: btn_h };
        renderer.draw_image(core_image::Image::new(self.up_icon.clone()), up_rect, clip);

        // Down arrow
        let down_rect = Rectangle { x: bounds.x, y: bounds.y + bounds.height - btn_h, width: bar_w, height: btn_h };
        renderer.draw_image(core_image::Image::new(self.down_icon.clone()), down_rect, clip);

        // Thumb
        if geom.thumb_height > 0.0 {
            let thumb_rect = Rectangle {
                x: bounds.x,
                y: bounds.y + geom.track_top + geom.thumb_y,
                width: bar_w,
                height: geom.thumb_height,
            };
            renderer.draw_image(core_image::Image::new(self.thumb_icon.clone()), thumb_rect, clip);
        }
    }
}

impl<'a, R: UiRenderer + 'static> From<ToolkitScrollbar> for Element<'a, Message, R> {
    fn from(w: ToolkitScrollbar) -> Self {
        Element::new(w)
    }
}

/// Clipped list viewport that forwards mouse-wheel scrolling to the paired `ToolkitScrollbar`.
pub(super) struct ScrollListViewport<'a, R: UiRenderer> {
    pub(super) list: ScrollList,
    pub(super) total_rows: usize,
    pub(super) visible_rows: usize,
    pub(super) scroll_offset: usize,
    pub(super) row_height: f32,
    pub(super) interactive: bool,
    pub(super) child: Element<'a, Message, R>,
}

impl<'a, R: UiRenderer> Widget<Message, iced_core::Theme, R> for ScrollListViewport<'a, R> {
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.child)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.child));
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &R, limits: &layout::Limits) -> layout::Node {
        let size = limits.resolve(Length::Fill, Length::Fill, Size::ZERO);
        let child_limits = layout::Limits::new(Size::new(size.width, 0.0), Size::new(size.width, f32::INFINITY));
        let child_node = self.child.as_widget_mut().layout(&mut tree.children[0], renderer, &child_limits);
        layout::Node::with_children(size, vec![child_node])
    }

    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &R, operation: &mut dyn Operation) {
        if let Some(child_layout) = layout.children().next() {
            self.child.as_widget_mut().operate(&mut tree.children[0], child_layout, renderer, operation);
        }
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &R,
        clipboard: &mut dyn iced_core::Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let child_viewport = bounds.intersection(viewport).unwrap_or(Rectangle::with_size(Size::ZERO));
        if let Some(child_layout) = layout.children().next() {
            let child_cursor = if cursor.is_over(bounds) { cursor } else { mouse::Cursor::Unavailable };
            self.child.as_widget_mut().update(
                &mut tree.children[0],
                event,
                child_layout,
                child_cursor,
                renderer,
                clipboard,
                shell,
                &child_viewport,
            );
        }
        if !shell.is_event_captured() && self.interactive {
            if let Event::Mouse(mouse::Event::WheelScrolled { delta }) = event {
                if cursor.is_over(bounds) {
                    let geom = ScrollGeometry::compute(
                        bounds.height,
                        ScrollRange {
                            total_rows: self.total_rows,
                            visible_rows: self.visible_rows,
                            scroll_offset: self.scroll_offset,
                        },
                    );
                    let d = wheel_delta_rows(*delta, self.row_height);
                    if d != 0 && geom.max_scroll > 0 {
                        let next = geom.step_by(d);
                        if next != geom.scroll_offset {
                            shell.publish(Message::ScrollSet { list: self.list, offset: next });
                        }
                        shell.capture_event();
                    }
                }
            }
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &R,
    ) -> mouse::Interaction {
        let bounds = layout.bounds();
        if !cursor.is_over(bounds) {
            return mouse::Interaction::None;
        }
        if let Some(child_layout) = layout.children().next() {
            let child_viewport = bounds.intersection(viewport).unwrap_or(Rectangle::with_size(Size::ZERO));
            self.child.as_widget().mouse_interaction(&tree.children[0], child_layout, cursor, &child_viewport, renderer)
        } else {
            mouse::Interaction::None
        }
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut R,
        theme: &iced_core::Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let Some(clip) = bounds.intersection(viewport) else {
            return;
        };
        if let Some(child_layout) = layout.children().next() {
            let child_cursor = if cursor.is_over(bounds) { cursor } else { mouse::Cursor::Unavailable };
            renderer.with_layer(clip, |renderer| {
                self.child.as_widget().draw(
                    &tree.children[0],
                    renderer,
                    theme,
                    style,
                    child_layout,
                    child_cursor,
                    &clip,
                );
            });
        }
    }
}

impl<'a, R: UiRenderer + 'static> From<ScrollListViewport<'a, R>> for Element<'a, Message, R> {
    fn from(w: ScrollListViewport<'a, R>) -> Self {
        Element::new(w)
    }
}

/// Draws a text child clipped out of `covering_rect` (matching toolkit `DrawClippedText`),
/// while leaving surrounding row highlight quads unclipped.
struct ClippedText<'a, R: UiRenderer> {
    covering_rect: Option<Rectangle>,
    child: Element<'a, Message, R>,
}

impl<'a, R: UiRenderer> Widget<Message, iced_core::Theme, R> for ClippedText<'a, R> {
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.child)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.child));
    }

    fn size(&self) -> Size<Length> {
        self.child.as_widget().size()
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &R, limits: &layout::Limits) -> layout::Node {
        let child_node = self.child.as_widget_mut().layout(&mut tree.children[0], renderer, limits);
        let size = child_node.size();
        layout::Node::with_children(size, vec![child_node])
    }

    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &R, operation: &mut dyn Operation) {
        if let Some(child_layout) = layout.children().next() {
            self.child.as_widget_mut().operate(&mut tree.children[0], child_layout, renderer, operation);
        }
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut R,
        theme: &iced_core::Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let Some(child_layout) = layout.children().next() else {
            return;
        };
        if let Some(cover) = self.covering_rect {
            let Some(clip) = layout.bounds().intersection(viewport) else {
                return;
            };
            for strip in ee_iced::hud_widgets::subtract_rects(clip, &[cover]) {
                renderer.with_layer(strip, |renderer| {
                    self.child.as_widget().draw(
                        &tree.children[0],
                        renderer,
                        theme,
                        style,
                        child_layout,
                        cursor,
                        &strip,
                    );
                });
            }
        } else {
            self.child.as_widget().draw(&tree.children[0], renderer, theme, style, child_layout, cursor, viewport);
        }
    }
}

pub(super) fn clip_text<'a, R: UiRenderer + 'static>(
    covering_rect: Option<Rectangle>,
    child: Element<'a, Message, R>,
) -> Element<'a, Message, R> {
    if covering_rect.is_some() {
        Element::new(ClippedText { covering_rect, child })
    } else {
        child
    }
}

/// Unconditionally isolates its child in a fresh renderer layer so modal dialogs draw strictly above
/// underlying form text (including text inside clipped list viewports).
pub(super) struct ModalLayer<'a, R: UiRenderer> {
    pub(super) child: Element<'a, Message, R>,
}

impl<'a, R: UiRenderer> Widget<Message, iced_core::Theme, R> for ModalLayer<'a, R> {
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.child)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.child));
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &R, limits: &layout::Limits) -> layout::Node {
        let size = limits.resolve(Length::Fill, Length::Fill, Size::ZERO);
        let child_node = self.child.as_widget_mut().layout(&mut tree.children[0], renderer, limits);
        layout::Node::with_children(size, vec![child_node])
    }

    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &R, operation: &mut dyn Operation) {
        if let Some(child_layout) = layout.children().next() {
            self.child.as_widget_mut().operate(&mut tree.children[0], child_layout, renderer, operation);
        }
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &R,
        clipboard: &mut dyn iced_core::Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        if let Some(child_layout) = layout.children().next() {
            self.child.as_widget_mut().update(
                &mut tree.children[0],
                event,
                child_layout,
                cursor,
                renderer,
                clipboard,
                shell,
                viewport,
            );
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &R,
    ) -> mouse::Interaction {
        if let Some(child_layout) = layout.children().next() {
            self.child.as_widget().mouse_interaction(&tree.children[0], child_layout, cursor, viewport, renderer)
        } else {
            mouse::Interaction::None
        }
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut R,
        theme: &iced_core::Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let Some(clip) = bounds.intersection(viewport) else {
            return;
        };
        if let Some(child_layout) = layout.children().next() {
            renderer.with_layer(clip, |renderer| {
                self.child.as_widget().draw(&tree.children[0], renderer, theme, style, child_layout, cursor, &clip);
            });
        }
    }
}

impl<'a, R: UiRenderer + 'static> From<ModalLayer<'a, R>> for Element<'a, Message, R> {
    fn from(w: ModalLayer<'a, R>) -> Self {
        Element::new(w)
    }
}
