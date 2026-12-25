//! A picture of fixed size with its controls at their places, and what is drawn in layers over it.

use super::*;

/// Positions each child at an explicit [`Rectangle`] within the canvas without intermediate `Space`/`container`
/// wrappers that would occlude sibling widgets from mouse hit-testing in a `Stack`.
pub struct FixedCanvas<'a, M, R> {
    items: Vec<(Rectangle, Element<'a, M, iced_core::Theme, R>)>,
    keys: CanvasKeys,
    /// Index where controls begin: items at `>= layer_split` are drawn in a fresh `renderer.with_layer` pass
    /// so `iced_wgpu` composites controls (text, buttons, minimap) ON TOP of any `LayeredQuad` backgrounds.
    layer_split: Option<usize>,
    width: Length,
    height: Length,
}

/// (Control id, child index) for controls whose position in the draw list can change mid-click.
#[derive(Clone, Default, PartialEq)]
struct CanvasKeys(Vec<(u32, usize)>);

impl<'a, M, R: crate::UiRenderer> FixedCanvas<'a, M, R> {
    pub fn new(items: Vec<(Rectangle, Element<'a, M, iced_core::Theme, R>)>) -> Self {
        Self { items, keys: CanvasKeys::default(), layer_split: None, width: Length::Fill, height: Length::Fill }
    }

    pub fn with_layer_split(items: Vec<(Rectangle, Element<'a, M, iced_core::Theme, R>)>, split: usize) -> Self {
        Self { layer_split: Some(split), ..Self::new(items) }
    }

    /// Keep each keyed control's input state across insertions and removals elsewhere on the canvas.
    pub fn keyed(mut self, keys: Vec<(u32, usize)>) -> Self {
        self.keys = CanvasKeys(keys);
        self
    }
}

impl<M, R: crate::UiRenderer> Widget<M, iced_core::Theme, R> for FixedCanvas<'_, M, R> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<CanvasKeys>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(self.keys.clone())
    }

    fn size(&self) -> Size<Length> {
        Size::new(self.width, self.height)
    }

    fn children(&self) -> Vec<Tree> {
        self.items.iter().map(|(_, el)| Tree::new(el)).collect()
    }

    fn diff(&self, tree: &mut Tree) {
        let previous = tree.state.downcast_mut::<CanvasKeys>();
        if *previous != self.keys {
            // Move all old keyed children out first. A removed control must never hand a
            // pending press to a different button that now occupies the same index.
            let mut saved = std::collections::BTreeMap::new();
            for &(id, index) in &previous.0 {
                saved.insert(id, std::mem::replace(&mut tree.children[index], Tree::empty()));
            }
            tree.children.resize_with(self.items.len(), Tree::empty);
            for &(id, index) in &self.keys.0 {
                tree.children[index] = saved.remove(&id).unwrap_or_else(Tree::empty);
            }
            previous.clone_from(&self.keys);
        }
        let elements: Vec<&Element<'_, M, iced_core::Theme, R>> = self.items.iter().map(|(_, el)| el).collect();
        tree.diff_children(&elements);
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &R, limits: &layout::Limits) -> layout::Node {
        let total = limits.resolve(self.width, self.height, Size::ZERO);
        let mut nodes = Vec::with_capacity(self.items.len());
        for ((rect, el), child_tree) in self.items.iter_mut().zip(tree.children.iter_mut()) {
            let child_size = Size::new(rect.width.max(1.0), rect.height.max(1.0));
            let child_limits = layout::Limits::new(child_size, child_size);
            let mut node = el.as_widget_mut().layout(child_tree, renderer, &child_limits);
            node.move_to_mut(Point::new(rect.x, rect.y));
            nodes.push(node);
        }
        layout::Node::with_children(total, nodes)
    }

    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &R, operation: &mut dyn Operation) {
        operation.container(None, layout.bounds());
        operation.traverse(&mut |operation| {
            self.items.iter_mut().zip(&mut tree.children).zip(layout.children()).for_each(
                |(((_, child), state), child_layout)| {
                    child.as_widget_mut().operate(state, child_layout, renderer, operation);
                },
            );
        });
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &R,
        clipboard: &mut dyn iced_core::Clipboard,
        shell: &mut Shell<'_, M>,
        viewport: &Rectangle,
    ) {
        // Deliver events in reverse (topmost child first). Only mask the cursor if a higher child actually
        // captured the event, so overlapping decorative backgrounds never block buttons below or beside them.
        let mut child_cursor = cursor;
        for (((_, child), state), child_layout) in
            self.items.iter_mut().zip(&mut tree.children).zip(layout.children()).rev()
        {
            child.as_widget_mut().update(
                state,
                event,
                child_layout,
                child_cursor,
                renderer,
                clipboard,
                shell,
                viewport,
            );
            if shell.is_event_captured() {
                child_cursor = mouse::Cursor::Unavailable;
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
        for (((_, child), state), child_layout) in self.items.iter().zip(&tree.children).zip(layout.children()).rev() {
            let interaction = child.as_widget().mouse_interaction(state, child_layout, cursor, viewport, renderer);
            if interaction != mouse::Interaction::None {
                return interaction;
            }
        }
        mouse::Interaction::None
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
        let split = self.layer_split.unwrap_or(self.items.len()).min(self.items.len());
        let children: Vec<_> = self.items.iter().zip(&tree.children).zip(layout.children()).collect();
        for (((_, child), state), child_layout) in &children[..split] {
            child.as_widget().draw(state, renderer, theme, style, *child_layout, cursor, viewport);
        }
        if split < children.len() {
            let clip = layout.bounds().intersection(viewport).unwrap_or(*viewport);
            renderer.with_layer(clip, |renderer| {
                for (((_, child), state), child_layout) in &children[split..] {
                    child.as_widget().draw(state, renderer, theme, style, *child_layout, cursor, viewport);
                }
            });
        }
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &R,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, M, iced_core::Theme, R>> {
        let overlays: Vec<_> = self
            .items
            .iter_mut()
            .zip(&mut tree.children)
            .zip(layout.children())
            .filter_map(|(((_, child), state), child_layout)| {
                child.as_widget_mut().overlay(state, child_layout, renderer, viewport, translation)
            })
            .collect();
        (!overlays.is_empty()).then(|| overlay::Group::with_children(overlays).overlay())
    }
}

impl<'a, M: 'a, R: crate::UiRenderer + 'a> From<FixedCanvas<'a, M, R>> for Element<'a, M, iced_core::Theme, R> {
    fn from(w: FixedCanvas<'a, M, R>) -> Self {
        Element::new(w)
    }
}

// =====================================================================================================================
// LayeredQuad
// =====================================================================================================================

/// A solid or translucent rectangle drawn inside its own `renderer.with_layer` pass so `iced_wgpu`
/// composites it in exact z-order over any `draw_image` sprites drawn before it.
pub struct LayeredQuad {
    color: Color,
    width: Length,
    height: Length,
}

impl LayeredQuad {
    pub fn new(color: Color) -> Self {
        Self { color, width: Length::Fill, height: Length::Fill }
    }
}

impl<M, R: crate::UiRenderer> Widget<M, iced_core::Theme, R> for LayeredQuad {
    fn size(&self) -> Size<Length> {
        Size::new(self.width, self.height)
    }

    fn layout(&mut self, _tree: &mut Tree, _renderer: &R, limits: &layout::Limits) -> layout::Node {
        layout::Node::new(limits.resolve(self.width, self.height, Size::ZERO))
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
        let Some(clip) = bounds.intersection(viewport) else { return };
        renderer.with_layer(clip, |renderer| {
            renderer.fill_quad(renderer::Quad { bounds, ..renderer::Quad::default() }, Background::Color(self.color));
        });
    }
}

impl<'a, M: 'a, R: crate::UiRenderer + 'a> From<LayeredQuad> for Element<'a, M, iced_core::Theme, R> {
    fn from(w: LayeredQuad) -> Self {
        Element::new(w)
    }
}

// =====================================================================================================================
// DrawClippedText support: subtract_rects + ClippedLabel
// =====================================================================================================================

/// Splits `bounds` into non-overlapping rectangles outside every rectangle in `clips`
/// (matching `UIForm::DrawClippedText`).
pub fn subtract_rects(bounds: Rectangle, clips: &[Rectangle]) -> Vec<Rectangle> {
    if bounds.width <= 0.0 || bounds.height <= 0.0 {
        return Vec::new();
    }
    let mut pieces = vec![bounds];
    for clip in clips {
        if clip.width <= 0.0 || clip.height <= 0.0 {
            continue;
        }
        let mut next = Vec::with_capacity(pieces.len());
        let cl = clip.x;
        let ct = clip.y;
        let cr = clip.x + clip.width;
        let cb = clip.y + clip.height;
        for r in pieces {
            let rl = r.x;
            let rt = r.y;
            let rr = r.x + r.width;
            let rb = r.y + r.height;
            if cr <= rl || cl >= rr || cb <= rt || ct >= rb {
                next.push(r);
                continue;
            }
            if ct > rt {
                next.push(Rectangle { x: rl, y: rt, width: rr - rl, height: ct - rt });
            }
            if cb < rb {
                next.push(Rectangle { x: rl, y: cb, width: rr - rl, height: rb - cb });
            }
            let mid_t = rt.max(ct);
            let mid_b = rb.min(cb);
            if mid_b > mid_t {
                if cl > rl {
                    next.push(Rectangle { x: rl, y: mid_t, width: cl - rl, height: mid_b - mid_t });
                }
                if cr < rr {
                    next.push(Rectangle { x: cr, y: mid_t, width: rr - cr, height: mid_b - mid_t });
                }
            }
        }
        pieces = next;
        if pieces.is_empty() {
            break;
        }
    }
    pieces
}

/// HUD text label that clips its text outside covering dialog rectangles (`UIForm::DrawClippedText`).
pub struct ClippedLabel {
    pub(super) content: String,
    pub(super) font: iced_core::Font,
    pub(super) text_size: f32,
    pub(super) text_color: Color,
    pub(super) align_x: text::Alignment,
    pad_x: f32,
    background: Option<Color>,
    pub(super) border_color: Color,
    pub(super) border_width: f32,
    pub(super) exclude_rects: Vec<Rectangle>,
}

impl ClippedLabel {
    pub fn new(
        content: impl Into<String>,
        font: iced_core::Font,
        text_size: f32,
        text_color: Color,
        align_x: text::Alignment,
        exclude_rects: Vec<Rectangle>,
    ) -> Self {
        Self {
            content: content.into(),
            font,
            text_size,
            text_color,
            align_x,
            pad_x: 0.0,
            background: None,
            border_color: Color::from_rgb8(120, 112, 92),
            border_width: 0.0,
            exclude_rects,
        }
    }

    pub fn pad_x(mut self, pad_x: f32) -> Self {
        self.pad_x = pad_x;
        self
    }

    pub fn background(mut self, background: Option<Color>) -> Self {
        self.background = background;
        self
    }

    pub fn border(mut self, color: Color, width: f32) -> Self {
        self.border_color = color;
        self.border_width = width;
        self
    }
}

impl<M, R: crate::UiRenderer> Widget<M, iced_core::Theme, R> for ClippedLabel {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(&mut self, _tree: &mut Tree, _renderer: &R, limits: &layout::Limits) -> layout::Node {
        layout::Node::new(limits.resolve(Length::Fill, Length::Fill, Size::ZERO))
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
        let Some(clip) = bounds.intersection(viewport) else { return };
        if self.background.is_some() || self.border_width > 0.0 {
            let border = Border { color: self.border_color, width: self.border_width, radius: 0.0.into() };
            renderer.fill_quad(
                renderer::Quad { bounds, border, ..renderer::Quad::default() },
                self.background.map(Background::Color).unwrap_or(Background::Color(Color::TRANSPARENT)),
            );
        }
        if self.content.is_empty() {
            return;
        }
        let pieces = subtract_rects(clip, &self.exclude_rects);
        if pieces.is_empty() {
            return;
        }
        let tx = match self.align_x {
            text::Alignment::Left => bounds.x + self.pad_x,
            text::Alignment::Right => bounds.x + bounds.width - self.pad_x,
            _ => bounds.center_x(),
        };
        let pos = Point::new(tx, bounds.center_y());
        for piece in pieces {
            let text_val = iced_core::Text {
                content: self.content.clone(),
                // iced's text cache lays the text out at this width and does not read `wrapping` (iced_graphics
                // 0.14 text/cache.rs): a label shaping a pixel wider than it was measured lost its last word to a
                // second line the clip hid. Unbounded it stays on one line (placed by its own width) and the clip
                // cuts it at the label.
                bounds: Size::new(f32::INFINITY, bounds.height),
                size: Pixels(self.text_size),
                line_height: text::LineHeight::default(),
                font: self.font,
                align_x: self.align_x,
                align_y: alignment::Vertical::Center,
                shaping: text::Shaping::Advanced,
                wrapping: text::Wrapping::None,
            };
            renderer.with_layer(piece, |r| r.fill_text(text_val, pos, self.text_color, clip));
        }
    }
}

impl<'a, M: 'a, R: crate::UiRenderer + 'a> From<ClippedLabel> for Element<'a, M, iced_core::Theme, R> {
    fn from(w: ClippedLabel) -> Self {
        Element::new(w)
    }
}
