//! Panels, backgrounds and frames.

use super::*;

/// Static 9-slice panel widget (e.g. `TabBorder.png` or `Dialog2.png`).
pub struct NineSlicePanel {
    skin: LobbyNineSlice,
    sx: f32,
    sy: f32,
}

impl NineSlicePanel {
    pub fn new(skin: LobbyNineSlice, sx: f32, sy: f32) -> Self {
        NineSlicePanel { skin, sx, sy }
    }
}

impl<M, R: UiRenderer> Widget<M, iced_core::Theme, R> for NineSlicePanel {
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
        self.skin.draw(renderer, layout.bounds(), self.sx, self.sy, viewport);
    }
}

impl<'a, M: 'a, R: UiRenderer + 'a> From<NineSlicePanel> for Element<'a, M, R> {
    fn from(w: NineSlicePanel) -> Self {
        Element::new(w)
    }
}

/// 2px 3D etched horizontal separator (`MSSeperator`).
pub struct EtchedSeparator;

impl<M, R: UiRenderer> Widget<M, iced_core::Theme, R> for EtchedSeparator {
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
        _viewport: &Rectangle,
    ) {
        let b = layout.bounds();
        let y = b.y.floor();
        renderer.fill_quad(
            renderer::Quad {
                bounds: Rectangle { x: b.x, y, width: b.width, height: 1.0 },
                border: Border::default(),
                shadow: Default::default(),
                snap: false,
            },
            Background::Color(BORDER_SHADOW),
        );
        renderer.fill_quad(
            renderer::Quad {
                bounds: Rectangle { x: b.x, y: y + 1.0, width: b.width, height: 1.0 },
                border: Border::default(),
                shadow: Default::default(),
                snap: false,
            },
            Background::Color(BORDER_LIGHT),
        );
    }
}

impl<'a, M: 'a, R: UiRenderer + 'a> From<EtchedSeparator> for Element<'a, M, R> {
    fn from(w: EtchedSeparator) -> Self {
        Element::new(w)
    }
}

/// Native-pixel repeating tile widget matching `ee_won_gui`'s `ImageComponent { Tile: true }`.
///
/// Unlike `TiledSprite` (which stretches tiles to match `UIStretchedTiledBackground`'s `w + 1` stride),
/// `ee_won_gui` blits `MainBackgroundTile.jpg` at exact `tile_w x tile_h` native pixel stride from `(0, 0)`.
pub struct LobbyTiledBg {
    handle: image::Handle,
    tile_w: f32,
    tile_h: f32,
}

impl LobbyTiledBg {
    pub fn new(handle: image::Handle, tile_w: f32, tile_h: f32) -> Self {
        LobbyTiledBg { handle, tile_w: tile_w.max(1.0), tile_h: tile_h.max(1.0) }
    }
}

impl<M, R: UiRenderer> Widget<M, iced_core::Theme, R> for LobbyTiledBg {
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
        let cols = (bounds.width / self.tile_w).ceil().max(1.0) as u32;
        let rows = (bounds.height / self.tile_h).ceil().max(1.0) as u32;
        for r in 0..rows {
            let y = bounds.y + (r as f32) * self.tile_h;
            for c in 0..cols {
                let x = bounds.x + (c as f32) * self.tile_w;
                let rect = Rectangle { x, y, width: self.tile_w, height: self.tile_h };
                if rect.intersection(&clip).is_some() {
                    let pic =
                        image::Image::new(self.handle.clone()).filter_method(image::FilterMethod::Nearest).snap(true);
                    renderer.draw_image(pic, rect, clip);
                }
            }
        }
    }
}

impl<'a, M: 'a, R: UiRenderer + 'a> From<LobbyTiledBg> for Element<'a, M, R> {
    fn from(w: LobbyTiledBg) -> Self {
        Element::new(w)
    }
}

/// Draws a bitmap anchored at `(bounds.x, bounds.y)` clipped to `bounds`: 1:1 native pixels when the picture already
/// covers `bounds` (matching `ee_won_gui`'s `ImageComponent { mStretch: false }` at 1024x768), and uniformly scaled up
/// (`Cover`) on wider displays so e.g. `bkg_fleet.jpg` (`1014x600`) fills the tab body without a dark gap on the right.
pub struct LobbyClippedImage {
    handle: image::Handle,
    native_w: f32,
    native_h: f32,
}

impl LobbyClippedImage {
    pub fn new(handle: image::Handle, native_w: f32, native_h: f32) -> Self {
        LobbyClippedImage { handle, native_w, native_h }
    }

    pub(crate) fn drawn_rect(&self, bounds: Rectangle) -> (Rectangle, image::FilterMethod) {
        let scale = (bounds.width / self.native_w.max(1.0)).max(bounds.height / self.native_h.max(1.0)).max(1.0);
        let filter = if scale > 1.0 { image::FilterMethod::Linear } else { image::FilterMethod::Nearest };
        let rect = Rectangle {
            x: bounds.x.round(),
            y: bounds.y.round(),
            width: (self.native_w * scale).round(),
            height: (self.native_h * scale).round(),
        };
        (rect, filter)
    }
}

impl<M, R: UiRenderer> Widget<M, iced_core::Theme, R> for LobbyClippedImage {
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
        let (rect, filter) = self.drawn_rect(bounds);
        let pic = image::Image::new(self.handle.clone()).filter_method(filter).snap(true);
        renderer.draw_image(pic, rect, clip);
    }
}

impl<'a, M: 'a, R: UiRenderer + 'a> From<LobbyClippedImage> for Element<'a, M, R> {
    fn from(w: LobbyClippedImage) -> Self {
        Element::new(w)
    }
}

/// 1px sunken 3D frame matching `RectangleComponent3D { Up: false, Thickness: 1 }`.
pub struct SunkenFrame3D {
    pub thickness: f32,
    pub fill: Option<Color>,
}

impl<M, R: UiRenderer> Widget<M, iced_core::Theme, R> for SunkenFrame3D {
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
        _viewport: &Rectangle,
    ) {
        let b = layout.bounds();
        let x0 = b.x.round();
        let y0 = b.y.round();
        let w = b.width.round();
        let h = b.height.round();
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let quad = |x: f32, y: f32, qw: f32, qh: f32| renderer::Quad {
            bounds: Rectangle { x, y, width: qw, height: qh },
            border: Border::default(),
            shadow: Default::default(),
            snap: false,
        };
        if let Some(bg) = self.fill {
            renderer.fill_quad(quad(x0, y0, w, h), Background::Color(bg));
        }
        if self.thickness >= 2.0 {
            // Outer 1px dark shadow (top/left) + light highlight (bottom/right)
            renderer.fill_quad(quad(x0, y0, w, 1.0), Background::Color(BORDER_DARK));
            renderer.fill_quad(quad(x0, y0, 1.0, h), Background::Color(BORDER_DARK));
            renderer.fill_quad(quad(x0, y0 + h - 1.0, w, 1.0), Background::Color(BORDER_LIGHT));
            renderer.fill_quad(quad(x0 + w - 1.0, y0, 1.0, h), Background::Color(BORDER_LIGHT));
            // Inner 1px shadow (top/left) + face (bottom/right)
            if w > 2.0 && h > 2.0 {
                renderer.fill_quad(quad(x0 + 1.0, y0 + 1.0, w - 2.0, 1.0), Background::Color(BORDER_SHADOW));
                renderer.fill_quad(quad(x0 + 1.0, y0 + 1.0, 1.0, h - 2.0), Background::Color(BORDER_SHADOW));
                renderer.fill_quad(quad(x0 + 1.0, y0 + h - 2.0, w - 2.0, 1.0), Background::Color(BORDER_FACE));
                renderer.fill_quad(quad(x0 + w - 2.0, y0 + 1.0, 1.0, h - 2.0), Background::Color(BORDER_FACE));
            }
        } else {
            renderer.fill_quad(quad(x0, y0, w, 1.0), Background::Color(BORDER_SHADOW));
            renderer.fill_quad(quad(x0, y0, 1.0, h), Background::Color(BORDER_SHADOW));
            renderer.fill_quad(quad(x0, y0 + h - 1.0, w, 1.0), Background::Color(BORDER_LIGHT));
            renderer.fill_quad(quad(x0 + w - 1.0, y0, 1.0, h), Background::Color(BORDER_LIGHT));
        }
    }
}

impl<'a, M: 'a, R: UiRenderer + 'a> From<SunkenFrame3D> for Element<'a, M, R> {
    fn from(w: SunkenFrame3D) -> Self {
        Element::new(w)
    }
}

/// 2px etched 3D group frame (`MSEtchedFrameGroup`: outer `BORDER_SHADOW`, inner `BORDER_LIGHT` on all 4 sides).
pub struct EtchedFrame3D {
    pub fill: Option<Color>,
}

impl<M, R: UiRenderer> Widget<M, iced_core::Theme, R> for EtchedFrame3D {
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
        _viewport: &Rectangle,
    ) {
        let b = layout.bounds();
        let x0 = b.x.round();
        let y0 = b.y.round();
        let w = b.width.round();
        let h = b.height.round();
        if w <= 2.0 || h <= 2.0 {
            return;
        }
        let quad = |x: f32, y: f32, qw: f32, qh: f32| renderer::Quad {
            bounds: Rectangle { x, y, width: qw, height: qh },
            border: Border::default(),
            shadow: Default::default(),
            snap: false,
        };
        if let Some(bg) = self.fill {
            renderer.fill_quad(quad(x0 + 1.0, y0 + 1.0, w - 2.0, h - 2.0), Background::Color(bg));
        }
        // Top & left etched groove: outer shadow, inner light
        renderer.fill_quad(quad(x0, y0, w - 1.0, 1.0), Background::Color(BORDER_SHADOW));
        renderer.fill_quad(quad(x0, y0, 1.0, h - 1.0), Background::Color(BORDER_SHADOW));
        renderer.fill_quad(quad(x0 + 1.0, y0 + 1.0, w - 3.0, 1.0), Background::Color(BORDER_LIGHT));
        renderer.fill_quad(quad(x0 + 1.0, y0 + 1.0, 1.0, h - 3.0), Background::Color(BORDER_LIGHT));
        // Bottom & right etched groove: inner shadow, outer light
        renderer.fill_quad(quad(x0 + 1.0, y0 + h - 2.0, w - 2.0, 1.0), Background::Color(BORDER_SHADOW));
        renderer.fill_quad(quad(x0 + w - 2.0, y0 + 1.0, 1.0, h - 2.0), Background::Color(BORDER_SHADOW));
        renderer.fill_quad(quad(x0, y0 + h - 1.0, w, 1.0), Background::Color(BORDER_LIGHT));
        renderer.fill_quad(quad(x0 + w - 1.0, y0, 1.0, h), Background::Color(BORDER_LIGHT));
    }
}

impl<'a, M: 'a, R: UiRenderer + 'a> From<EtchedFrame3D> for Element<'a, M, R> {
    fn from(w: EtchedFrame3D) -> Self {
        Element::new(w)
    }
}
