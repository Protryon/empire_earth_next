//! HUD-specific safe widgets for the in-game HUD (form 11, `scott_main_game_form`).
//!
//! - [`TiledSprite`]: draws an `image::Handle` tiled `across` x `down` times across its layout bounds
//!   (matching `UIStretchedTiledBackground`: `tile_w = bounds.width / across`, `tile_h = bounds.height / down`),
//!   snapped to whole pixels and clipped to `bounds` so sub-tile edges never bleed.
//! - [`SpriteButton`]: draws a sprite-cut button (normal / pressed `image::Handle`, optional overlay icon,
//!   optional aligned text label, optional backdrop/border, disabled dimming) and reports itself to the
//!   fixture's [`ProbeTag`].
//! - [`HudMinimap`]: draws the minimap image inside a black frame with 4 crisp 1px camera viewport trapezoid
//!   lines clipped to `bounds`, and forwards left/right clicks with normalized `[0..1]` coordinates.
//! - [`HudStatusBar`]: draws a toolkit-style status bar (translucent track, optional border, proportional fill,
//!   optional centered readout).

use iced_core::layout::{self, Layout};
use iced_core::widget::tree::{self, Tree};
use iced_core::widget::{Operation, Widget};
use iced_core::{
    alignment, image, mouse, overlay, renderer, text, Background, Border, Color, Element, Event, Length, Pixels, Point,
    Rectangle, Shell, Size, Vector,
};

use crate::probe::ProbeTag;

// =====================================================================================================================
// TiledSprite
// =====================================================================================================================

/// Draws `handle` stretched or tiled (`across` x `down`) across its layout bounds, clipped cleanly to `bounds`.
pub struct TiledSprite {
    handle: image::Handle,
    across: f32,
    down: f32,
    width: Length,
    height: Length,
}

impl TiledSprite {
    /// A single stretched sprite (`across = 1.0`, `down = 1.0`).
    pub fn single(handle: image::Handle) -> Self {
        Self { handle, across: 1.0, down: 1.0, width: Length::Fill, height: Length::Fill }
    }

    /// A sprite tiled `across` times horizontally and `down` times vertically (`UIStretchedTiledBackground`).
    pub fn tiled(handle: image::Handle, across: f32, down: f32) -> Self {
        Self {
            handle,
            across: across.abs().max(0.01),
            down: down.abs().max(0.01),
            width: Length::Fill,
            height: Length::Fill,
        }
    }

    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = width.into();
        self
    }

    pub fn height(mut self, height: impl Into<Length>) -> Self {
        self.height = height.into();
        self
    }
}

impl<M, R: crate::UiRenderer> Widget<M, iced_core::Theme, R> for TiledSprite {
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
        if bounds.width <= 0.0 || bounds.height <= 0.0 {
            return;
        }
        // Match `UIStretchedTiledBackground` (`ee_ui/src/background.rs`): inclusive `rect.width() = bounds.width - 1.0`,
        // tile span `w = rect_w / across`, stride `w + 1.0`, each tile's `[x, x + w]` rounded to nearest inclusive
        // pixel (`+ 1.0` exclusive). Single-tile sprites (`across == 1.0`, `down == 1.0`) fill `bounds` directly.
        if (self.across - 1.0).abs() < 1e-4 && (self.down - 1.0).abs() < 1e-4 {
            let picture = image::Image::new(self.handle.clone()).filter_method(image::FilterMethod::Linear).snap(false);
            renderer.draw_image(picture, bounds, clip);
            return;
        }
        let rect_w = (bounds.width - 1.0).max(0.0);
        let rect_h = (bounds.height - 1.0).max(0.0);
        let tile_w = rect_w / self.across;
        let tile_h = rect_h / self.down;
        let stride_x = tile_w + 1.0;
        let stride_y = tile_h + 1.0;
        let cols = if self.across <= 1.0 { 1 } else { ((rect_w / stride_x).floor() as u32 + 1).clamp(1, 64) };
        let rows = if self.down <= 1.0 { 1 } else { ((rect_h / stride_y).floor() as u32 + 1).clamp(1, 64) };

        for row in 0..rows {
            let fy = bounds.y + row as f32 * stride_y;
            let y0 = fy.round();
            let y1 = (fy + tile_h).round() + 1.0;
            if y1 <= y0 {
                continue;
            }
            for col in 0..cols {
                let fx = bounds.x + col as f32 * stride_x;
                let x0 = fx.round();
                let x1 = (fx + tile_w).round() + 1.0;
                if x1 <= x0 {
                    continue;
                }
                let tile_rect = Rectangle { x: x0, y: y0, width: x1 - x0, height: y1 - y0 };
                let picture =
                    image::Image::new(self.handle.clone()).filter_method(image::FilterMethod::Linear).snap(false);
                renderer.draw_image(picture, tile_rect, clip);
            }
        }
    }
}

impl<'a, M: 'a, R: crate::UiRenderer + 'a> From<TiledSprite> for Element<'a, M, iced_core::Theme, R> {
    fn from(w: TiledSprite) -> Self {
        Element::new(w)
    }
}

// =====================================================================================================================
// SpriteButton
// =====================================================================================================================

#[derive(Default)]
struct SpriteButtonState {
    pressed: bool,
    hovered: bool,
}

/// Interactive HUD button drawn from sprite cuts (`normal` / `pressed`), with optional overlay icon and label.
pub struct SpriteButton<'a, M> {
    key: &'static str,
    underlay: Option<image::Handle>,
    dither: Option<image::Handle>,
    normal: Option<image::Handle>,
    pressed: Option<image::Handle>,
    overlay: Option<image::Handle>,
    backdrop: Option<Color>,
    border_color: Option<Color>,
    border_width: f32,
    label: String,
    count_label: String,
    font: iced_core::Font,
    text_size: f32,
    text_color: Color,
    align_x: text::Alignment,
    forced_pressed: bool,
    disabled: bool,
    width: Length,
    height: Length,
    on_press: Option<M>,
    on_hover: Option<Box<dyn Fn(bool) -> M + 'a>>,
}

impl<'a, M: Clone> SpriteButton<'a, M> {
    pub fn new(key: &'static str) -> Self {
        Self {
            key,
            underlay: None,
            dither: None,
            normal: None,
            pressed: None,
            overlay: None,
            backdrop: None,
            border_color: None,
            border_width: 0.0,
            label: String::new(),
            count_label: String::new(),
            font: iced_core::Font::DEFAULT,
            text_size: 12.0,
            text_color: Color::WHITE,
            align_x: text::Alignment::Center,
            forced_pressed: false,
            disabled: false,
            width: Length::Fill,
            height: Length::Fill,
            on_press: None,
            on_hover: None,
        }
    }

    /// Icon image drawn full-bleed UNDER the normal/pressed border sprite (e.g. `EEUIFMGStatusButton` icon).
    pub fn underlay(mut self, handle: Option<image::Handle>) -> Self {
        self.underlay = handle;
        self
    }

    /// Dither image drawn over `underlay` (under the border) when `disabled` is true.
    pub fn dither(mut self, handle: Option<image::Handle>) -> Self {
        self.dither = handle;
        self
    }

    /// Build-queue count drawn at the top-left corner `(x + 3, y + 1)`.
    pub fn count_label(mut self, label: impl Into<String>, font: iced_core::Font, size: f32) -> Self {
        self.count_label = label.into();
        self.font = font;
        self.text_size = size;
        self
    }

    pub fn normal(mut self, handle: Option<image::Handle>) -> Self {
        self.normal = handle;
        self
    }

    pub fn pressed(mut self, handle: Option<image::Handle>) -> Self {
        self.pressed = handle;
        self
    }

    pub fn overlay(mut self, handle: Option<image::Handle>) -> Self {
        self.overlay = handle;
        self
    }

    pub fn backdrop(mut self, color: Option<Color>) -> Self {
        self.backdrop = color;
        self
    }

    pub fn border(mut self, color: Color, width: f32) -> Self {
        self.border_color = Some(color);
        self.border_width = width;
        self
    }

    pub fn label(mut self, label: impl Into<String>, font: iced_core::Font, size: f32, color: Color) -> Self {
        self.label = label.into();
        self.font = font;
        self.text_size = size;
        self.text_color = color;
        self
    }

    pub fn align_x(mut self, align_x: text::Alignment) -> Self {
        self.align_x = align_x;
        self
    }

    pub fn forced_pressed(mut self, pressed: bool) -> Self {
        self.forced_pressed = pressed;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = width.into();
        self
    }

    pub fn height(mut self, height: impl Into<Length>) -> Self {
        self.height = height.into();
        self
    }

    pub fn on_press(mut self, message: M) -> Self {
        self.on_press = Some(message);
        self
    }

    pub fn on_hover(mut self, hover: impl Fn(bool) -> M + 'a) -> Self {
        self.on_hover = Some(Box::new(hover));
        self
    }
}

impl<M: Clone, R: crate::UiRenderer> Widget<M, iced_core::Theme, R> for SpriteButton<'_, M> {
    fn size(&self) -> Size<Length> {
        Size::new(self.width, self.height)
    }

    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<SpriteButtonState>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(SpriteButtonState::default())
    }

    fn layout(&mut self, _tree: &mut Tree, _renderer: &R, limits: &layout::Limits) -> layout::Node {
        layout::Node::new(limits.resolve(self.width, self.height, Size::ZERO))
    }

    fn operate(&mut self, _tree: &mut Tree, layout: Layout<'_>, _renderer: &R, operation: &mut dyn Operation) {
        if !self.key.is_empty() {
            let mut tag = ProbeTag { key: self.key, label: self.label.clone() };
            operation.custom(None, layout.bounds(), &mut tag);
        }
        if !self.label.is_empty() {
            operation.text(None, layout.bounds(), &self.label);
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
        shell: &mut Shell<'_, M>,
        _viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_mut::<SpriteButtonState>();
        let over = cursor.is_over(layout.bounds());
        if over != state.hovered {
            state.hovered = over;
            if let Some(hover) = &self.on_hover {
                shell.publish(hover(over));
            }
        }
        if self.disabled {
            state.pressed = false;
            return;
        }
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) if over && self.on_press.is_some() => {
                state.pressed = true;
                shell.capture_event();
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) if state.pressed => {
                state.pressed = false;
                if over {
                    if let Some(m) = self.on_press.clone() {
                        shell.publish(m);
                    }
                    shell.capture_event();
                }
            }
            _ => {}
        }
    }

    fn mouse_interaction(
        &self,
        _tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &R,
    ) -> mouse::Interaction {
        if !self.disabled && self.on_press.is_some() && cursor.is_over(layout.bounds()) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::None
        }
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut R,
        _theme: &iced_core::Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let Some(clip) = bounds.intersection(viewport) else { return };
        let state = tree.state.downcast_ref::<SpriteButtonState>();
        let is_pressed = self.forced_pressed || (state.pressed && state.hovered);

        if self.backdrop.is_some() || self.border_color.is_some() {
            let border = match self.border_color {
                Some(color) => Border { color, width: self.border_width, radius: 0.0.into() },
                None => Border::default(),
            };
            renderer.fill_quad(
                renderer::Quad { bounds, border, ..renderer::Quad::default() },
                self.backdrop.map(Background::Color).unwrap_or(Background::Color(Color::TRANSPARENT)),
            );
        }

        if let Some(underlay) = &self.underlay {
            let picture = image::Image::new(underlay.clone()).filter_method(image::FilterMethod::Linear).snap(false);
            renderer.draw_image(picture, bounds, clip);
            if self.disabled {
                if let Some(dither) = &self.dither {
                    renderer.with_layer(clip, |renderer| {
                        let dp =
                            image::Image::new(dither.clone()).filter_method(image::FilterMethod::Linear).snap(false);
                        renderer.draw_image(dp, bounds, clip);
                    });
                }
            }
        }

        let sprite = if is_pressed { self.pressed.as_ref().or(self.normal.as_ref()) } else { self.normal.as_ref() };
        if let Some(handle) = sprite {
            if self.underlay.is_some() {
                renderer.with_layer(clip, |renderer| {
                    let picture =
                        image::Image::new(handle.clone()).filter_method(image::FilterMethod::Linear).snap(false);
                    renderer.draw_image(picture, bounds, clip);
                });
            } else {
                let picture = image::Image::new(handle.clone()).filter_method(image::FilterMethod::Linear).snap(false);
                renderer.draw_image(picture, bounds, clip);
            }
        }

        if let Some(overlay) = &self.overlay {
            let inset = (bounds.width.min(bounds.height) * 0.08).round();
            let inner = Rectangle {
                x: bounds.x + inset,
                y: bounds.y + inset,
                width: (bounds.width - inset * 2.0).max(1.0),
                height: (bounds.height - inset * 2.0).max(1.0),
            };
            let picture = image::Image::new(overlay.clone()).filter_method(image::FilterMethod::Linear).snap(false);
            renderer.draw_image(picture, inner, clip);
        }

        if self.disabled && (self.underlay.is_none() || self.dither.is_none()) {
            renderer.fill_quad(
                renderer::Quad { bounds, ..renderer::Quad::default() },
                Background::Color(Color::from_rgba(0.0, 0.0, 0.0, 0.45)),
            );
        }

        if !self.count_label.is_empty() {
            renderer.fill_text(
                iced_core::Text {
                    content: self.count_label.clone(),
                    bounds: Size::new((bounds.width - 4.0).max(1.0), bounds.height),
                    size: Pixels(self.text_size),
                    line_height: text::LineHeight::default(),
                    font: self.font,
                    align_x: text::Alignment::Left,
                    align_y: alignment::Vertical::Top,
                    shaping: text::Shaping::Advanced,
                    wrapping: text::Wrapping::None,
                },
                Point::new(bounds.x + 3.0, bounds.y + 1.0),
                Color::WHITE,
                clip,
            );
        }

        if !self.label.is_empty() {
            let tx = match self.align_x {
                text::Alignment::Left => bounds.x + 3.0,
                text::Alignment::Right => bounds.x + bounds.width - 3.0,
                _ => bounds.center_x(),
            };
            let color = if self.disabled {
                Color::from_rgba(self.text_color.r, self.text_color.g, self.text_color.b, 0.5)
            } else {
                self.text_color
            };
            renderer.fill_text(
                iced_core::Text {
                    content: self.label.clone(),
                    bounds: Size::new((bounds.width - 4.0).max(1.0), bounds.height),
                    size: Pixels(self.text_size),
                    line_height: text::LineHeight::default(),
                    font: self.font,
                    align_x: self.align_x,
                    align_y: alignment::Vertical::Center,
                    shaping: text::Shaping::Advanced,
                    wrapping: text::Wrapping::None,
                },
                Point::new(tx, bounds.center_y()),
                color,
                clip,
            );
        }
    }
}

impl<'a, M: Clone + 'a, R: crate::UiRenderer + 'a> From<SpriteButton<'a, M>> for Element<'a, M, iced_core::Theme, R> {
    fn from(w: SpriteButton<'a, M>) -> Self {
        Element::new(w)
    }
}

// =====================================================================================================================
// HudMinimap
// =====================================================================================================================

/// Minimap widget: black backdrop, minimap texture (CPU-composited or future R3.8 GPU texture), and 4 crisp 1px
/// white camera viewport trapezoid lines clipped to `bounds`.
pub struct HudMinimap {
    image: Option<image::Handle>,
    /// Four line segments in normalized `[0..1]` minimap coordinates: `[x0, y0, x1, y1]`.
    camera_lines: [[f32; 4]; 4],
    show_lines: bool,
    width: Length,
    height: Length,
}

impl HudMinimap {
    pub fn new(image: Option<image::Handle>, camera_lines: [[f32; 4]; 4], show_lines: bool) -> Self {
        Self { image, camera_lines, show_lines, width: Length::Fill, height: Length::Fill }
    }

    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = width.into();
        self
    }

    pub fn height(mut self, height: impl Into<Length>) -> Self {
        self.height = height.into();
        self
    }
}

/// Draws a 1px axis-stepped line clipped to `clip` using `renderer.fill_quad`.
fn draw_thin_line<R: iced_core::Renderer>(
    renderer: &mut R,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    color: Color,
    clip: Rectangle,
) {
    let dx = x1 - x0;
    let dy = y1 - y0;
    let steps = dx.abs().max(dy.abs()).ceil() as i32;
    if steps <= 0 {
        return;
    }
    let steps = steps.min(512);
    // Fast path for horizontal/vertical lines: 1 quad instead of `steps` quads.
    if dy.abs() < 0.5 {
        let left = x0.min(x1).round();
        let right = x0.max(x1).round().max(left + 1.0);
        let y = y0.round();
        if let Some(q) = Rectangle::new(Point::new(left, y), Size::new(right - left, 1.0)).intersection(&clip) {
            renderer.fill_quad(renderer::Quad { bounds: q, ..renderer::Quad::default() }, Background::Color(color));
        }
        return;
    }
    if dx.abs() < 0.5 {
        let top = y0.min(y1).round();
        let bottom = y0.max(y1).round().max(top + 1.0);
        let x = x0.round();
        if let Some(q) = Rectangle::new(Point::new(x, top), Size::new(1.0, bottom - top)).intersection(&clip) {
            renderer.fill_quad(renderer::Quad { bounds: q, ..renderer::Quad::default() }, Background::Color(color));
        }
        return;
    }
    let inv = 1.0 / steps as f32;
    for i in 0..=steps {
        let t = i as f32 * inv;
        let px = (x0 + dx * t).round();
        let py = (y0 + dy * t).round();
        let pt = Rectangle::new(Point::new(px, py), Size::new(1.0, 1.0));
        if let Some(q) = pt.intersection(&clip) {
            renderer.fill_quad(renderer::Quad { bounds: q, ..renderer::Quad::default() }, Background::Color(color));
        }
    }
}

impl<M, R: crate::UiRenderer> Widget<M, iced_core::Theme, R> for HudMinimap {
    fn size(&self) -> Size<Length> {
        Size::new(self.width, self.height)
    }

    fn layout(&mut self, _tree: &mut Tree, _renderer: &R, limits: &layout::Limits) -> layout::Node {
        layout::Node::new(limits.resolve(self.width, self.height, Size::ZERO))
    }

    fn operate(&mut self, _tree: &mut Tree, layout: Layout<'_>, _renderer: &R, operation: &mut dyn Operation) {
        let mut tag = ProbeTag { key: "hud_minimap", label: String::new() };
        operation.custom(None, layout.bounds(), &mut tag);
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
        renderer.fill_quad(renderer::Quad { bounds, ..renderer::Quad::default() }, Background::Color(Color::BLACK));
        if let Some(handle) = &self.image {
            let picture = image::Image::new(handle.clone()).filter_method(image::FilterMethod::Nearest).snap(false);
            renderer.draw_image(picture, bounds, clip);
        }
        if self.show_lines {
            // Draw camera lines in a new layer so iced_wgpu composites them ON TOP of the minimap image.
            renderer.with_layer(clip, |renderer| {
                for [nx0, ny0, nx1, ny1] in self.camera_lines {
                    let x0 = bounds.x + nx0 * bounds.width;
                    let y0 = bounds.y + ny0 * bounds.height;
                    let x1 = bounds.x + nx1 * bounds.width;
                    let y1 = bounds.y + ny1 * bounds.height;
                    draw_thin_line(renderer, x0, y0, x1, y1, Color::WHITE, clip);
                }
            });
        }
    }
}

impl<'a, M: 'a, R: crate::UiRenderer + 'a> From<HudMinimap> for Element<'a, M, iced_core::Theme, R> {
    fn from(w: HudMinimap) -> Self {
        Element::new(w)
    }
}

// =====================================================================================================================
// HudStatusBar
// =====================================================================================================================

/// Toolkit-style status bar (HP / energy / progress) with optional left icon, top/bottom value labels,
/// proportional fill, and optional upgradeable backdrop.
pub struct HudStatusBar {
    fraction: f32,
    fill_color: Color,
    track_color: Color,
    border_color: Color,
    icon: Option<image::Handle>,
    show_backdrop: bool,
    text: String,
    value_top: String,
    value_bottom: String,
    font: iced_core::Font,
    text_size: f32,
    text_color: Color,
    width: Length,
    height: Length,
}

impl HudStatusBar {
    pub fn new(fraction: f32, fill_color: Color, track_color: Color, border_color: Color) -> Self {
        Self {
            fraction: fraction.clamp(0.0, 1.0),
            fill_color,
            track_color,
            border_color,
            icon: None,
            show_backdrop: true,
            text: String::new(),
            value_top: String::new(),
            value_bottom: String::new(),
            font: iced_core::Font::DEFAULT,
            text_size: 11.0,
            text_color: Color::WHITE,
            width: Length::Fill,
            height: Length::Fill,
        }
    }

    pub fn icon(mut self, icon: Option<image::Handle>) -> Self {
        self.icon = icon;
        self
    }

    pub fn show_backdrop(mut self, show: bool) -> Self {
        self.show_backdrop = show;
        self
    }

    /// Toolkit `EEUIFMGStatusBar` two-line right-aligned values (`value_top` above the bar, `value_bottom` below).
    pub fn values(
        mut self,
        value_top: impl Into<String>,
        value_bottom: impl Into<String>,
        font: iced_core::Font,
        size: f32,
        color: Color,
    ) -> Self {
        self.value_top = value_top.into();
        self.value_bottom = value_bottom.into();
        self.font = font;
        self.text_size = size;
        self.text_color = color;
        self
    }

    pub fn text(mut self, text: impl Into<String>, font: iced_core::Font, size: f32, color: Color) -> Self {
        self.text = text.into();
        self.font = font;
        self.text_size = size;
        self.text_color = color;
        self
    }

    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = width.into();
        self
    }

    pub fn height(mut self, height: impl Into<Length>) -> Self {
        self.height = height.into();
        self
    }
}

impl<M, R: crate::UiRenderer> Widget<M, iced_core::Theme, R> for HudStatusBar {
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

        let toolkit_mode = self.icon.is_some() || !self.value_top.is_empty() || !self.value_bottom.is_empty();
        if toolkit_mode {
            // Match `EEUIFMGStatusBar` (`status_bar_calls.rs`): optional upgradeable backdrop, left square icon,
            // thin centered bar at `inset = height * 0.46`, top-right `value_top`, bottom-right `value_bottom`.
            if self.show_backdrop {
                renderer.fill_quad(
                    renderer::Quad {
                        bounds,
                        border: Border { color: self.border_color, width: 1.0, radius: 0.0.into() },
                        ..renderer::Quad::default()
                    },
                    Background::Color(self.track_color),
                );
            }
            let border = 1.0;
            let icon_size = (bounds.width.min(bounds.height) - (border * 2.0 + 0.125)).max(1.0);
            if let Some(icon) = &self.icon {
                let icon_rect = Rectangle {
                    x: (bounds.x + border).round(),
                    y: (bounds.y + border).round(),
                    width: icon_size.round(),
                    height: icon_size.round(),
                };
                let picture = image::Image::new(icon.clone()).filter_method(image::FilterMethod::Linear).snap(false);
                renderer.draw_image(picture, icon_rect, clip);
            }
            let inset = bounds.height * 0.46;
            let bar_left = (bounds.x + icon_size).round();
            let bar_right = (bounds.x + bounds.width - (border + 2.0)).round();
            let bar_top = (bounds.y + inset).round();
            let bar_bottom = (bounds.y + bounds.height - inset).round().max(bar_top + 2.0);
            let bar_w = (bar_right - bar_left).max(0.0);
            let bar_h = (bar_bottom - bar_top).max(2.0);
            if bar_w > 1.0 {
                let bar_rect = Rectangle { x: bar_left, y: bar_top, width: bar_w, height: bar_h };
                renderer.fill_quad(
                    renderer::Quad { bounds: bar_rect, ..renderer::Quad::default() },
                    Background::Color(Color::from_rgb8(116, 116, 116)),
                );
                let fill_w = (bar_w * self.fraction).round();
                if fill_w > 0.5 {
                    let fill_rect = Rectangle { x: bar_left, y: bar_top, width: fill_w, height: bar_h };
                    renderer.fill_quad(
                        renderer::Quad { bounds: fill_rect, ..renderer::Quad::default() },
                        Background::Color(self.fill_color),
                    );
                }
            }
            let text_right = bounds.x + bounds.width - border;
            let text_w = (bounds.width - border * 2.0).max(1.0);
            if !self.value_top.is_empty() {
                let top_h = (bar_top - (bounds.y + border + 2.0)).max(self.text_size);
                renderer.fill_text(
                    iced_core::Text {
                        content: self.value_top.clone(),
                        bounds: Size::new(text_w, top_h),
                        size: Pixels(self.text_size),
                        line_height: text::LineHeight::default(),
                        font: self.font,
                        align_x: text::Alignment::Right,
                        align_y: alignment::Vertical::Center,
                        shaping: text::Shaping::Advanced,
                        wrapping: text::Wrapping::None,
                    },
                    Point::new(text_right, bounds.y + border + 2.0 + top_h * 0.5),
                    self.text_color,
                    clip,
                );
            }
            if !self.value_bottom.is_empty() {
                let bot_top = bar_bottom + 2.0;
                let bot_h = (bounds.y + bounds.height - border - bot_top).max(self.text_size);
                renderer.fill_text(
                    iced_core::Text {
                        content: self.value_bottom.clone(),
                        bounds: Size::new(text_w, bot_h),
                        size: Pixels(self.text_size),
                        line_height: text::LineHeight::default(),
                        font: self.font,
                        align_x: text::Alignment::Right,
                        align_y: alignment::Vertical::Center,
                        shaping: text::Shaping::Advanced,
                        wrapping: text::Wrapping::None,
                    },
                    Point::new(text_right, bot_top + bot_h * 0.5),
                    self.text_color,
                    clip,
                );
            }
            return;
        }

        if self.show_backdrop {
            renderer.fill_quad(
                renderer::Quad {
                    bounds,
                    border: Border { color: self.border_color, width: 1.0, radius: 0.0.into() },
                    ..renderer::Quad::default()
                },
                Background::Color(self.track_color),
            );
        }
        let inner_w = (bounds.width - 2.0).max(0.0) * self.fraction;
        let inner_h = (bounds.height - 2.0).max(0.0);
        if inner_w > 0.5 && inner_h > 0.5 {
            let fill_rect = Rectangle { x: bounds.x + 1.0, y: bounds.y + 1.0, width: inner_w, height: inner_h };
            renderer.fill_quad(
                renderer::Quad { bounds: fill_rect, ..renderer::Quad::default() },
                Background::Color(self.fill_color),
            );
        }
        if !self.text.is_empty() {
            renderer.fill_text(
                iced_core::Text {
                    content: self.text.clone(),
                    bounds: bounds.size(),
                    size: Pixels(self.text_size),
                    line_height: text::LineHeight::default(),
                    font: self.font,
                    align_x: text::Alignment::Center,
                    align_y: alignment::Vertical::Center,
                    shaping: text::Shaping::Advanced,
                    wrapping: text::Wrapping::None,
                },
                Point::new(bounds.center_x(), bounds.center_y()),
                self.text_color,
                clip,
            );
        }
    }
}

impl<'a, M: 'a, R: crate::UiRenderer + 'a> From<HudStatusBar> for Element<'a, M, iced_core::Theme, R> {
    fn from(w: HudStatusBar) -> Self {
        Element::new(w)
    }
}

// =====================================================================================================================
// HudUnitIconBar (selected-units strip, control 222 / EEUICUnitIconBar)
// =====================================================================================================================

/// One unit slot in [`HudUnitIconBar`].
#[derive(Clone, Debug)]
pub struct UnitIconSlot {
    pub icon: Option<image::Handle>,
    pub health: f32,
    pub marked: bool,
}

/// Selected-units icon strip (`EEUICUnitIconBar`, control 222): unit portrait icons with top HP bars and bevel frames.
pub struct HudUnitIconBar {
    slots: Vec<UnitIconSlot>,
    frame: Option<image::Handle>,
    icon_size: (f32, f32),
    spacing: f32,
    width: Length,
    height: Length,
}

impl HudUnitIconBar {
    pub fn new(slots: Vec<UnitIconSlot>, frame: Option<image::Handle>, icon_size: (f32, f32), spacing: f32) -> Self {
        Self { slots, frame, icon_size, spacing: spacing.clamp(0.05, 1.0), width: Length::Fill, height: Length::Fill }
    }
}

impl<M, R: crate::UiRenderer> Widget<M, iced_core::Theme, R> for HudUnitIconBar {
    fn size(&self) -> Size<Length> {
        Size::new(self.width, self.height)
    }

    fn layout(&mut self, _tree: &mut Tree, _renderer: &R, limits: &layout::Limits) -> layout::Node {
        layout::Node::new(limits.resolve(self.width, self.height, Size::ZERO))
    }

    fn operate(&mut self, _tree: &mut Tree, layout: Layout<'_>, _renderer: &R, operation: &mut dyn Operation) {
        let mut tag = ProbeTag { key: "hud_unit_icon_bar", label: String::new() };
        operation.custom(None, layout.bounds(), &mut tag);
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
        if self.slots.is_empty() || bounds.width <= 0.0 || bounds.height <= 0.0 {
            return;
        }
        let icon_h = if self.icon_size.1 > 1.0 { self.icon_size.1 } else { bounds.height };
        let icon_w = if self.icon_size.0 > 1.0 { self.icon_size.0 } else { icon_h };
        let step = icon_w * self.spacing + 1.0;
        let offset = bounds.height * 0.1;
        let black_h = bounds.height * 0.18 + offset;
        let bar_top = bounds.y + bounds.height * 0.09;
        let bar_h = offset.max(1.0);
        let icon_y = bounds.y + black_h;
        let icon_draw_h = (icon_h - black_h).max(1.0);

        // Pass 1: unit icons.
        for (i, slot) in self.slots.iter().enumerate() {
            let x = bounds.x + i as f32 * step;
            if x >= bounds.x + bounds.width {
                break;
            }
            if let Some(handle) = &slot.icon {
                let rect = Rectangle { x, y: icon_y, width: icon_w, height: icon_draw_h };
                let picture = image::Image::new(handle.clone()).filter_method(image::FilterMethod::Linear).snap(false);
                renderer.draw_image(picture, rect, clip);
            }
        }

        // Pass 2: black/red/green HP bar strips on top of the top strip of each icon.
        renderer.with_layer(clip, |renderer| {
            for (i, slot) in self.slots.iter().enumerate() {
                let x = bounds.x + i as f32 * step;
                if x >= bounds.x + bounds.width {
                    break;
                }
                let hp = slot.health.clamp(0.0, 1.0);
                let black_rect = Rectangle { x, y: bounds.y, width: icon_w, height: black_h };
                renderer.fill_quad(
                    renderer::Quad { bounds: black_rect, ..renderer::Quad::default() },
                    Background::Color(Color::BLACK),
                );
                let bar_left = x + icon_w * 0.1;
                let bar_total = icon_w * 0.8;
                let green_w = (bar_total * hp).max(0.0);
                let red_w = (bar_total - green_w).max(0.0);
                if red_w > 0.5 {
                    let red_rect = Rectangle { x: bar_left + green_w, y: bar_top, width: red_w, height: bar_h };
                    renderer.fill_quad(
                        renderer::Quad { bounds: red_rect, ..renderer::Quad::default() },
                        Background::Color(Color::from_rgb8(255, 0, 0)),
                    );
                }
                if green_w > 0.5 {
                    let green_rect = Rectangle { x: bar_left, y: bar_top, width: green_w, height: bar_h };
                    renderer.fill_quad(
                        renderer::Quad { bounds: green_rect, ..renderer::Quad::default() },
                        Background::Color(Color::from_rgb8(0, 255, 0)),
                    );
                }
            }
        });

        // Pass 3: bevel frame overlay + optional red selection outline.
        renderer.with_layer(clip, |renderer| {
            for (i, slot) in self.slots.iter().enumerate() {
                let x = bounds.x + i as f32 * step;
                if x >= bounds.x + bounds.width {
                    break;
                }
                let frame_rect = Rectangle { x, y: bounds.y, width: icon_w, height: icon_h };
                if let Some(frame) = &self.frame {
                    let picture =
                        image::Image::new(frame.clone()).filter_method(image::FilterMethod::Linear).snap(false);
                    renderer.draw_image(picture, frame_rect, clip);
                }
                if slot.marked {
                    renderer.fill_quad(
                        renderer::Quad {
                            bounds: frame_rect,
                            border: Border { color: Color::from_rgb8(255, 0, 0), width: 1.0, radius: 0.0.into() },
                            ..renderer::Quad::default()
                        },
                        Background::Color(Color::TRANSPARENT),
                    );
                }
            }
        });
    }
}

impl<'a, M: 'a, R: crate::UiRenderer + 'a> From<HudUnitIconBar> for Element<'a, M, iced_core::Theme, R> {
    fn from(w: HudUnitIconBar) -> Self {
        Element::new(w)
    }
}

// =====================================================================================================================
// FixedCanvas
// =====================================================================================================================

/// Positions each child at an explicit [`Rectangle`] within the canvas without intermediate `Space`/`container`
/// wrappers that would occlude sibling widgets from mouse hit-testing in a `Stack`.
pub struct FixedCanvas<'a, M, R> {
    items: Vec<(Rectangle, Element<'a, M, iced_core::Theme, R>)>,
    /// Index where controls begin: items at `>= layer_split` are drawn in a fresh `renderer.with_layer` pass
    /// so `iced_wgpu` composites controls (text, buttons, minimap) ON TOP of any `LayeredQuad` backgrounds.
    layer_split: Option<usize>,
    width: Length,
    height: Length,
}

impl<'a, M, R: crate::UiRenderer> FixedCanvas<'a, M, R> {
    pub fn new(items: Vec<(Rectangle, Element<'a, M, iced_core::Theme, R>)>) -> Self {
        Self { items, layer_split: None, width: Length::Fill, height: Length::Fill }
    }

    pub fn with_layer_split(items: Vec<(Rectangle, Element<'a, M, iced_core::Theme, R>)>, split: usize) -> Self {
        Self { items, layer_split: Some(split), width: Length::Fill, height: Length::Fill }
    }
}

impl<M, R: crate::UiRenderer> Widget<M, iced_core::Theme, R> for FixedCanvas<'_, M, R> {
    fn size(&self) -> Size<Length> {
        Size::new(self.width, self.height)
    }

    fn children(&self) -> Vec<Tree> {
        self.items.iter().map(|(_, el)| Tree::new(el)).collect()
    }

    fn diff(&self, tree: &mut Tree) {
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
