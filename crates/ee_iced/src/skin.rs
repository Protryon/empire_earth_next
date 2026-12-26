//! The game's skinned widgets, drawn from the db's textures.
//!
//! [`ButtonSkin`]: a button texture's normal and pressed frames, each cut in three (`dbuicontrols`' `mNormalLeft`
//! and `mNormalRight` are where the stretched middle starts and ends; `mNormalTop`/`Bottom` the frame's rows). The
//! caps keep their aspect when there is room, the middle stretches. [`SkinnedButton`] draws it with a centred
//! label (in the focus colour while the pointer is over it) and reports itself to the fixture's probe.

use iced_core::layout::{self, Layout};
use iced_core::widget::tree::{self, Tree};
use iced_core::widget::{Operation, Widget};
use iced_core::{
    alignment, image, keyboard, mouse, renderer, text, Background, Border, Color, Element, Event, Length, Pixels,
    Point, Rectangle, Shell, Size,
};

use std::ops::Range;

use crate::probe::ProbeTag;

#[cfg(any(test, feature = "fallback"))]
mod raster;

/// The GPU samples tiled sprites directly. Software rendering needs
/// one raster so adjacent stretched spans have a common origin.
#[derive(Default)]
pub(crate) struct TileCache {
    #[cfg(any(test, feature = "fallback"))]
    tiles: raster::Tiles,
}

impl TileCache {
    pub(crate) fn fit(
        &self,
        handle: &image::Handle,
        filter: image::FilterMethod,
        bounds: Rectangle,
        repeat: [f32; 2],
        tiles: impl Iterator<Item = Rectangle>,
    ) -> Option<image::Handle> {
        #[cfg(any(test, feature = "fallback"))]
        {
            self.tiles.fit(handle, filter, bounds, repeat, tiles)
        }
        #[cfg(not(any(test, feature = "fallback")))]
        {
            let _ = (handle, filter, bounds, repeat, tiles);
            None
        }
    }
}

/// An RGBA picture (rows top first, 4 bytes a pixel).
///
/// A texture from a pack (`Data/Textures-4x`, docs/DATA_FORMATS.md "Texture packs") has two sizes: its pixels
/// (`width` x `height`) and its **logical** size, the original texture's (`logical_width` x `logical_height`), with
/// `scale` pixels to a logical one (1 for an original texture, 4 for a pack one, 2 at texture resolution 2). Every
/// rectangle the game names in a texture (the db's source rectangles, atlas cells, button frames) is in logical
/// pixels, and [`Rgba::cut`] takes logical pixels, so a cut is the same part of the picture at any scale; the part
/// keeps the pack's pixels.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rgba {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
    /// pixels per logical pixel (1: an original texture)
    pub scale: u32,
}

impl Rgba {
    /// RGB rows (3 bytes a pixel) as RGBA, opaque.
    pub fn from_rgb(width: u32, height: u32, pixels: &[u8]) -> Rgba {
        let pixels = pixels.as_chunks::<3>().0.iter().flat_map(|p| [p[0], p[1], p[2], 255]).collect();
        Rgba { width, height, pixels, scale: 1 }
    }

    /// The same picture with `scale` pixels to a logical one (a texture pack's file).
    pub fn with_scale(mut self, scale: u32) -> Rgba {
        self.scale = scale.max(1);
        self
    }

    /// The width in logical pixels (the original texture's).
    pub fn logical_width(&self) -> u32 {
        self.width / self.scale.max(1)
    }

    /// The height in logical pixels (the original texture's).
    pub fn logical_height(&self) -> u32 {
        self.height / self.scale.max(1)
    }

    /// The part `columns` x `rows`, in logical pixels (clamped to the picture), at the picture's scale.
    pub fn cut(&self, columns: Range<u32>, rows: Range<u32>) -> Rgba {
        let s = self.scale.max(1);
        let (x1, y1) = (columns.end.saturating_mul(s).min(self.width), rows.end.saturating_mul(s).min(self.height));
        let (x0, y0) = (columns.start.saturating_mul(s).min(x1), rows.start.saturating_mul(s).min(y1));
        let mut pixels = Vec::with_capacity(((x1 - x0) * (y1 - y0) * 4) as usize);
        for y in y0..y1 {
            let row = (y * self.width * 4) as usize;
            pixels.extend_from_slice(&self.pixels[row + (x0 * 4) as usize..row + (x1 * 4) as usize]);
        }
        Rgba { width: x1 - x0, height: y1 - y0, pixels, scale: s }
    }

    /// The picture with each pixel repeated `factor` x `factor` times (its logical size unchanged).
    fn upscale_nearest(&self, factor: u32) -> Rgba {
        if factor <= 1 {
            return self.clone();
        }
        let (w, h) = (self.width * factor, self.height * factor);
        let mut pixels = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            let row = ((y / factor) * self.width * 4) as usize;
            for x in 0..w {
                let i = row + ((x / factor) * 4) as usize;
                pixels.extend_from_slice(&self.pixels[i..i + 4]);
            }
        }
        Rgba { width: w, height: h, pixels, scale: self.scale.max(1) * factor }
    }

    /// Pictures side by side in a grid (`columns` wide, rows top first), as one picture: a tiled background.
    /// Tiles of different scales (a pack holding only some of them) are brought to the largest.
    pub fn tiles(tiles: &[Rgba], columns: usize) -> Rgba {
        let scale = tiles.iter().map(|t| t.scale.max(1)).max().unwrap_or(1);
        let owned: Vec<Rgba>;
        let tiles = if tiles.iter().all(|t| t.scale.max(1) == scale) {
            tiles
        } else {
            owned = tiles.iter().map(|t| t.upscale_nearest(scale / t.scale.max(1))).collect();
            &owned
        };
        let rows = tiles.len().div_ceil(columns.max(1));
        let width: u32 = tiles.iter().take(columns).map(|t| t.width).sum();
        let row_heights: Vec<u32> =
            (0..rows).map(|r| tiles[r * columns..].iter().take(columns).map(|t| t.height).max().unwrap_or(0)).collect();
        let height: u32 = row_heights.iter().sum();
        let mut out = Rgba { width, height, pixels: vec![0; (width * height * 4) as usize], scale };
        let mut top = 0;
        for (r, row_height) in row_heights.iter().enumerate() {
            let mut left = 0;
            for tile in tiles[r * columns..].iter().take(columns) {
                for y in 0..tile.height.min(height - top) {
                    let w = tile.width.min(width - left);
                    let src = (y * tile.width * 4) as usize;
                    let dst = (((top + y) * width + left) * 4) as usize;
                    out.pixels[dst..dst + (w * 4) as usize].copy_from_slice(&tile.pixels[src..src + (w * 4) as usize]);
                }
                left += tile.width;
            }
            top += row_height;
        }
        out
    }

    /// Mirrors the picture left-to-right.
    pub fn flip_h(&self) -> Rgba {
        let mut pixels = vec![0u8; self.pixels.len()];
        let w = self.width as usize;
        let h = self.height as usize;
        for y in 0..h {
            for x in 0..w {
                let src = (y * w + x) * 4;
                let dst = (y * w + (w - 1 - x)) * 4;
                pixels[dst..dst + 4].copy_from_slice(&self.pixels[src..src + 4]);
            }
        }
        Rgba { width: self.width, height: self.height, pixels, scale: self.scale }
    }

    /// Mirrors the picture top-to-bottom.
    pub fn flip_v(&self) -> Rgba {
        let mut pixels = vec![0u8; self.pixels.len()];
        let stride = (self.width * 4) as usize;
        let h = self.height as usize;
        for y in 0..h {
            let src = y * stride;
            let dst = (h - 1 - y) * stride;
            pixels[dst..dst + stride].copy_from_slice(&self.pixels[src..src + stride]);
        }
        Rgba { width: self.width, height: self.height, pixels, scale: self.scale }
    }

    /// Rotates the picture 90 degrees clockwise.
    pub fn rotate_cw(&self) -> Rgba {
        let (w, h) = (self.width as usize, self.height as usize);
        let mut pixels = vec![0u8; self.pixels.len()];
        for y in 0..h {
            for x in 0..w {
                let src = (y * w + x) * 4;
                let nx = h - 1 - y;
                let ny = x;
                let dst = (ny * h + nx) * 4;
                pixels[dst..dst + 4].copy_from_slice(&self.pixels[src..src + 4]);
            }
        }
        Rgba { width: self.height, height: self.width, pixels, scale: self.scale }
    }

    /// Rotates the picture 90 degrees counter-clockwise.
    pub fn rotate_ccw(&self) -> Rgba {
        let (w, h) = (self.width as usize, self.height as usize);
        let mut pixels = vec![0u8; self.pixels.len()];
        for y in 0..h {
            for x in 0..w {
                let src = (y * w + x) * 4;
                let nx = y;
                let ny = w - 1 - x;
                let dst = (ny * h + nx) * 4;
                pixels[dst..dst + 4].copy_from_slice(&self.pixels[src..src + 4]);
            }
        }
        Rgba { width: self.height, height: self.width, pixels, scale: self.scale }
    }

    /// Halves both dimensions with a 2x2 box filter (used when `texture_resolution == 2` drops one MIP level
    /// from a `Data/Textures-4x` texture). Pictures smaller than 2x2 are returned unchanged.
    pub fn downsample_2x(&self) -> Rgba {
        if self.width < 2 || self.height < 2 {
            return self.clone();
        }
        let nw = self.width / 2;
        let nh = self.height / 2;
        let stride = self.width as usize;
        let mut pixels = Vec::with_capacity((nw * nh * 4) as usize);
        for y in 0..nh as usize {
            for x in 0..nw as usize {
                let i00 = ((y * 2) * stride + x * 2) * 4;
                let i10 = ((y * 2) * stride + x * 2 + 1) * 4;
                let i01 = ((y * 2 + 1) * stride + x * 2) * 4;
                let i11 = ((y * 2 + 1) * stride + x * 2 + 1) * 4;
                for c in 0..4 {
                    let sum = u32::from(self.pixels[i00 + c])
                        + u32::from(self.pixels[i10 + c])
                        + u32::from(self.pixels[i01 + c])
                        + u32::from(self.pixels[i11 + c]);
                    pixels.push(((sum + 2) / 4) as u8);
                }
            }
        }
        // a pack picture keeps its logical size (one MIP level dropped); an original one is made smaller
        Rgba { width: nw, height: nh, pixels, scale: (self.scale / 2).max(1) }
    }

    /// The picture with its colour times `factor` (each channel clamped, alpha kept): a lit copy of a frame.
    pub fn brightened(&self, factor: f32) -> Rgba {
        let pixels = self
            .pixels
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|&[r, g, b, a]| {
                let lit = |c: u8| (f32::from(c) * factor).round().clamp(0.0, 255.0) as u8;
                [lit(r), lit(g), lit(b), a]
            })
            .collect();
        Rgba { pixels, ..self.clone() }
    }

    /// The picture as an iced image.
    pub fn handle(&self) -> image::Handle {
        image::Handle::from_rgba(self.width, self.height, self.pixels.clone())
    }

    /// The picture as an iced image, its pixels moved (a full-screen one is 48 MB at 4x).
    pub fn into_handle(self) -> image::Handle {
        image::Handle::from_rgba(self.width, self.height, self.pixels)
    }
}

/// One frame of a button, cut in three.
#[derive(Clone, Debug)]
pub struct Slices {
    pub left: image::Handle,
    pub middle: image::Handle,
    pub right: image::Handle,
    /// Cap widths and full frame dimensions in logical texels.
    pub left_width: f32,
    pub right_width: f32,
    pub width: f32,
    pub height: f32,
}

impl Slices {
    /// The frame `rows` of `texture`, its stretched middle `middle` (logical pixels) (the caps: the columns either side).
    pub fn cut(texture: &Rgba, middle: Range<u32>, rows: Range<u32>) -> Slices {
        Slices {
            left: texture.cut(0..middle.start, rows.clone()).handle(),
            middle: texture.cut(middle.clone(), rows.clone()).handle(),
            right: texture.cut(middle.end..texture.logical_width(), rows.clone()).handle(),
            left_width: middle.start as f32,
            right_width: texture.logical_width().saturating_sub(middle.end) as f32,
            width: texture.logical_width().max(1) as f32,
            height: rows.end.saturating_sub(rows.start).max(1) as f32,
        }
    }

    fn draw<R: crate::UiRenderer>(&self, renderer: &mut R, bounds: Rectangle, clip: Rectangle, _state: &State) {
        let start = bounds.x.round();
        let end = (bounds.x + bounds.width).round();
        // Fit the full frame on narrow buttons. Meeting the two caps directly
        // would cut out the crown of the gold border and leave a visible step.
        let scale = (bounds.height / self.height).min((end - start) / self.width);
        let middle_start = (start + (self.left_width * scale).round()).min(start + ((end - start) / 2.0).floor());
        let middle_end = (end - (self.right_width * scale).round()).max(middle_start);
        let y0 = bounds.y.round();
        let y1 = (bounds.y + bounds.height).round();
        #[cfg(any(test, feature = "fallback"))]
        let precompose = renderer.precompose_spans();
        let mut part = |handle: &image::Handle, x0: f32, x1: f32| {
            if x1 > x0 && y1 > y0 {
                let rect = Rectangle { x: x0, y: y0, width: x1 - x0, height: y1 - y0 };
                // Snap to physical pixels so adjacent slices meet on whole physical edges at fractional render scales
                // (e.g. 1.875x at 2560x1440): with `snap(false)`, a shared `.5` physical edge leaves a 1 px slit where
                // iced_wgpu's fragment `uv >= atlas.xy` check drops the boundary pixel.
                let picture = image::Image::new(handle.clone()).filter_method(image::FilterMethod::Linear).snap(true);
                renderer.draw_image(picture, rect, clip);
            }
        };
        // iced_tiny_skia quantizes each image's origin in its own source texels.
        // Draw the three translucent pieces as one image on the software canvas.
        #[cfg(any(test, feature = "fallback"))]
        if precompose {
            let widths = [middle_start - start, middle_end - middle_start, end - middle_end];
            if let Some(frame) = _state.frame.get(self, widths) {
                part(&frame, start, end);
                return;
            }
        }
        part(&self.left, start, middle_start);
        part(&self.middle, middle_start, middle_end);
        part(&self.right, middle_end, end);
    }
}

/// A button's look: its normal and pressed frames, the label's font, size and colours.
#[derive(Clone, Debug)]
pub struct ButtonSkin {
    pub normal: Slices,
    pub pressed: Slices,
    /// the frame while the pointer is over the button (the toolkit's focused bitmap, `mFocusedFileName`); `None`
    /// keeps the normal frame (the label's colour is then the only highlight)
    pub hovered: Option<Slices>,
    pub font: iced_core::Font,
    /// the label's size in the layout's pixels
    pub text_size: f32,
    pub text_color: Color,
    /// the label's colour while the pointer is over the button (`mFocusedLine*`)
    pub focus_color: Color,
}

#[derive(Default)]
struct State {
    pressed: bool,
    hovered: bool,
    #[cfg(any(test, feature = "fallback"))]
    frame: raster::Frame,
}

/// A button drawn from a [`ButtonSkin`].
pub struct SkinnedButton<'a, M> {
    skin: ButtonSkin,
    key: &'static str,
    label: String,
    width: Length,
    height: Length,
    focused: bool,
    on_press: Option<M>,
    on_hover: Option<Box<dyn Fn(bool) -> M + 'a>>,
}

impl<'a, M: Clone> SkinnedButton<'a, M> {
    /// `key` names the button to the fixture (`iclick`).
    pub fn new(skin: ButtonSkin, key: &'static str, label: impl Into<String>) -> Self {
        SkinnedButton {
            skin,
            key,
            label: label.into(),
            width: Length::Fill,
            height: Length::Fill,
            focused: false,
            on_press: None,
            on_hover: None,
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

    /// Highlights the button with a keyboard focus ring (`mFocusedLine*`) and enables Enter/Space activation.
    pub fn focused(mut self, focused: bool) -> Self {
        self.focused = focused;
        self
    }

    pub fn on_press(mut self, message: M) -> Self {
        self.on_press = Some(message);
        self
    }

    /// `hover(true)` when the pointer comes over the button, `hover(false)` when it leaves.
    pub fn on_hover(mut self, hover: impl Fn(bool) -> M + 'a) -> Self {
        self.on_hover = Some(Box::new(hover));
        self
    }
}

impl<M: Clone, R: crate::UiRenderer> Widget<M, iced_core::Theme, R> for SkinnedButton<'_, M> {
    fn size(&self) -> Size<Length> {
        Size::new(self.width, self.height)
    }

    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn layout(&mut self, _tree: &mut Tree, _renderer: &R, limits: &layout::Limits) -> layout::Node {
        layout::Node::new(limits.resolve(self.width, self.height, Size::ZERO))
    }

    fn operate(&mut self, _tree: &mut Tree, layout: Layout<'_>, _renderer: &R, operation: &mut dyn Operation) {
        let mut tag = ProbeTag { key: self.key, label: self.label.clone() };
        operation.custom(None, layout.bounds(), &mut tag);
        // the label as text too: iced_test's text selectors find the button by it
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
        let state = tree.state.downcast_mut::<State>();
        let over = cursor.is_over(layout.bounds());
        if over != state.hovered {
            state.hovered = over;
            if let Some(hover) = &self.on_hover {
                shell.publish(hover(over));
            }
        }
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) if over && self.on_press.is_some() => {
                state.pressed = true;
                shell.capture_event();
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) if state.pressed => {
                state.pressed = false;
                if over {
                    if let Some(message) = &self.on_press {
                        shell.publish(message.clone());
                    }
                }
                shell.capture_event();
            }
            Event::Keyboard(keyboard::Event::KeyPressed {
                key: keyboard::Key::Named(keyboard::key::Named::Enter | keyboard::key::Named::Space),
                ..
            }) if self.focused => {
                if let Some(message) = &self.on_press {
                    shell.publish(message.clone());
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
        if self.on_press.is_some() && cursor.is_over(layout.bounds()) {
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
        let state = tree.state.downcast_ref::<State>();
        let bounds = layout.bounds();
        let pressed = state.pressed && state.hovered;
        let hovered = state.hovered && self.on_press.is_some();
        let slices = match &self.skin.hovered {
            _ if pressed => &self.skin.pressed,
            Some(lit) if hovered => lit,
            _ => &self.skin.normal,
        };
        slices.draw(renderer, bounds, *viewport, state);
        if self.focused {
            renderer.fill_quad(
                renderer::Quad {
                    bounds,
                    border: Border { color: self.skin.focus_color, width: 2.0, radius: 0.0.into() },
                    ..renderer::Quad::default()
                },
                Background::Color(Color::TRANSPARENT),
            );
        }
        let color = if (state.hovered || self.focused) && self.on_press.is_some() {
            self.skin.focus_color
        } else {
            self.skin.text_color
        };
        // the pressed frame's label sits a pixel lower, as the original's
        let nudge = if pressed { 1.0 } else { 0.0 };
        text::Renderer::fill_text(
            renderer,
            text::Text {
                content: self.label.clone(),
                bounds: bounds.size(),
                size: Pixels(self.skin.text_size),
                line_height: text::LineHeight::default(),
                font: self.skin.font,
                align_x: text::Alignment::Center,
                align_y: alignment::Vertical::Center,
                shaping: text::Shaping::Advanced,
                wrapping: text::Wrapping::None,
            },
            Point::new(bounds.center_x(), bounds.center_y() + nudge),
            color,
            *viewport,
        );
    }
}

impl<'a, M: Clone + 'a, R: crate::UiRenderer + 'a> From<SkinnedButton<'a, M>> for Element<'a, M, iced_core::Theme, R> {
    fn from(button: SkinnedButton<'a, M>) -> Self {
        Element::new(button)
    }
}

#[cfg(test)]
#[path = "skin_tests.rs"]
mod widget_tests;

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(width: u32, height: u32) -> Rgba {
        let pixels = (0..width * height).flat_map(|i| [i as u8, (i >> 8) as u8, 7, 255]).collect();
        Rgba { width, height, pixels, scale: 1 }
    }

    #[test]
    fn a_cut_keeps_its_rows() {
        let p = picture(4, 3);
        let c = p.cut(1..3, 1..3);
        assert_eq!((c.width, c.height), (2, 2));
        // (1, 1) is pixel 5 of the 4-wide picture
        assert_eq!(&c.pixels[0..4], &p.pixels[5 * 4..5 * 4 + 4]);
        assert_eq!(&c.pixels[8..12], &p.pixels[(2 * 4 + 1) * 4..(2 * 4 + 1) * 4 + 4]);
        assert_eq!(p.cut(3..9, 0..9).width, 1);
    }

    #[test]
    fn a_pack_picture_is_cut_in_logical_pixels() {
        let p = picture(8, 6);
        let pack = p.upscale_nearest(4);
        assert_eq!((pack.width, pack.height, pack.scale), (32, 24, 4));
        assert_eq!((pack.logical_width(), pack.logical_height()), (8, 6));
        // the same part as the original's, at the pack's pixels
        assert_eq!(pack.cut(1..5, 2..6), p.cut(1..5, 2..6).upscale_nearest(4));
        // clamped to the logical size
        assert_eq!(pack.cut(6..20, 0..20), p.cut(6..20, 0..20).upscale_nearest(4));
        // mirrored and rotated parts keep the scale; one MIP level dropped halves it
        assert_eq!(pack.cut(0..2, 0..2).flip_h().scale, 4);
        assert_eq!(pack.rotate_cw().logical_width(), 6);
        let half = pack.downsample_2x();
        assert_eq!((half.width, half.scale, half.logical_width()), (16, 2, 8));
        assert_eq!(half.cut(1..5, 2..6), p.cut(1..5, 2..6).upscale_nearest(2));
        // a button cut in three: the same caps (logical texels) as the original's
        let a = Slices::cut(&p, 2..6, 1..4);
        let b = Slices::cut(&pack, 2..6, 1..4);
        assert_eq!((a.left_width, a.right_width, a.height), (b.left_width, b.right_width, b.height));
        let image::Handle::Rgba { width, pixels, .. } = &b.right else { panic!("an RGBA handle") };
        let want = p.cut(6..8, 1..4).upscale_nearest(4);
        assert_eq!((*width, &pixels[..]), (want.width, &want.pixels[..]));
    }

    #[test]
    fn tiles_of_mixed_scales_meet_at_the_largest() {
        // a pack holding only some tiles of a background
        let tiles = [picture(2, 2).upscale_nearest(4), picture(2, 2)];
        let all = Rgba::tiles(&tiles, 2);
        assert_eq!((all.width, all.height, all.scale), (16, 8, 4));
        assert_eq!(all.cut(2..4, 0..2), picture(2, 2).upscale_nearest(4));
    }

    #[test]
    fn tiles_go_side_by_side() {
        let tiles: Vec<Rgba> = (0..6).map(|_| picture(2, 2)).collect();
        let all = Rgba::tiles(&tiles, 3);
        assert_eq!((all.width, all.height), (6, 4));
        assert_eq!(&all.pixels[0..4], &tiles[0].pixels[0..4]);
    }

    #[test]
    fn rgb_gets_an_opaque_alpha() {
        let p = Rgba::from_rgb(1, 2, &[1, 2, 3, 4, 5, 6]);
        assert_eq!(p.pixels, vec![1, 2, 3, 255, 4, 5, 6, 255]);
    }

    #[test]
    fn flip_and_rotate_preserve_dimensions_and_pixels() {
        let p = picture(2, 3);
        let fh = p.flip_h();
        assert_eq!((fh.width, fh.height), (2, 3));
        assert_eq!(&fh.pixels[0..4], &p.pixels[4..8]);
        assert_eq!(&fh.pixels[4..8], &p.pixels[0..4]);
        let fv = p.flip_v();
        assert_eq!((fv.width, fv.height), (2, 3));
        assert_eq!(&fv.pixels[0..8], &p.pixels[16..24]);
        let r = p.rotate_cw();
        assert_eq!((r.width, r.height), (3, 2));
        // (x=0, y=2) moves to (nx=0, ny=0)
        assert_eq!(&r.pixels[0..4], &p.pixels[16..20]);
        // 4 rotations return to original
        assert_eq!(r.rotate_cw().rotate_cw().rotate_cw(), p);
        // CCW is the inverse of CW
        assert_eq!(r.rotate_ccw(), p);
        assert_eq!(p.rotate_ccw().rotate_cw(), p);
    }

    #[test]
    fn downsample_2x_averages_2x2_blocks() {
        let p = Rgba {
            width: 4,
            height: 2,
            pixels: vec![
                // row 0: (0,0)=[0,0,0,255], (1,0)=[40,80,120,255], (2,0)=[200,100,50,255], (3,0)=[200,100,50,255]
                0, 0, 0, 255, 40, 80, 120, 255, 200, 100, 50, 255, 200, 100, 50, 255,
                // row 1: (0,1)=[40,0,0,255], (1,1)=[80,80,120,255], (2,1)=[200,100,50,255], (3,1)=[200,100,50,255]
                40, 0, 0, 255, 80, 80, 120, 255, 200, 100, 50, 255, 200, 100, 50, 255,
            ],
            scale: 1,
        };
        let d = p.downsample_2x();
        assert_eq!((d.width, d.height), (2, 1));
        assert_eq!(&d.pixels[0..4], &[40, 40, 60, 255]);
        assert_eq!(&d.pixels[4..8], &[200, 100, 50, 255]);
        // 1x1 is unchanged
        let tiny = Rgba { width: 1, height: 1, pixels: vec![9, 8, 7, 255], scale: 1 };
        assert_eq!(tiny.downsample_2x(), tiny);
    }
}
