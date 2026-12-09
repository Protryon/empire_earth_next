//! Render-time font-family auditor: wraps any [`crate::UiRenderer`] to capture every [`iced_core::Font`] actually
//! requested while laying out and drawing an iced widget tree, and verifies each requested font resolves to a
//! compiled-in face via [`crate::check_builtin_font`].

use iced_core::text::Paragraph as _;
use iced_core::{
    image, mouse, renderer, text, Background, Color, Element, Font, Pixels, Point, Rectangle, Size, Theme,
    Transformation,
};

use crate::UiRenderer;

/// Transparent [`UiRenderer`] wrapper that records every [`Font`] passed to `fill_paragraph` or `fill_text`.
pub struct FontAuditRenderer<R> {
    inner: R,
    requested: Vec<Font>,
}

impl<R> FontAuditRenderer<R> {
    pub fn new(inner: R) -> Self {
        Self { inner, requested: Vec::new() }
    }

    pub fn requested_fonts(&self) -> &[Font] {
        &self.requested
    }

    fn record(&mut self, font: Font) {
        if !self.requested.contains(&font) {
            self.requested.push(font);
        }
    }
}

impl<R: iced_core::Renderer> iced_core::Renderer for FontAuditRenderer<R> {
    fn start_layer(&mut self, bounds: Rectangle) {
        self.inner.start_layer(bounds);
    }

    fn end_layer(&mut self) {
        self.inner.end_layer();
    }

    fn start_transformation(&mut self, transformation: Transformation) {
        self.inner.start_transformation(transformation);
    }

    fn end_transformation(&mut self) {
        self.inner.end_transformation();
    }

    fn fill_quad(&mut self, quad: renderer::Quad, background: impl Into<Background>) {
        self.inner.fill_quad(quad, background);
    }

    fn reset(&mut self, new_bounds: Rectangle) {
        self.inner.reset(new_bounds);
    }

    fn allocate_image(
        &mut self,
        handle: &image::Handle,
        callback: impl FnOnce(Result<image::Allocation, image::Error>) + Send + 'static,
    ) {
        self.inner.allocate_image(handle, callback);
    }
}

impl<R: image::Renderer<Handle = image::Handle>> image::Renderer for FontAuditRenderer<R> {
    type Handle = image::Handle;

    fn load_image(&self, handle: &Self::Handle) -> Result<image::Allocation, image::Error> {
        self.inner.load_image(handle)
    }

    fn measure_image(&self, handle: &Self::Handle) -> Option<Size<u32>> {
        self.inner.measure_image(handle)
    }

    fn draw_image(&mut self, img: image::Image<Self::Handle>, bounds: Rectangle, clip_bounds: Rectangle) {
        self.inner.draw_image(img, bounds, clip_bounds);
    }
}

impl<R: text::Renderer<Font = Font>> text::Renderer for FontAuditRenderer<R> {
    type Font = Font;
    type Paragraph = R::Paragraph;
    type Editor = R::Editor;

    const ICON_FONT: Self::Font = R::ICON_FONT;
    const CHECKMARK_ICON: char = R::CHECKMARK_ICON;
    const ARROW_DOWN_ICON: char = R::ARROW_DOWN_ICON;
    const SCROLL_UP_ICON: char = R::SCROLL_UP_ICON;
    const SCROLL_DOWN_ICON: char = R::SCROLL_DOWN_ICON;
    const SCROLL_LEFT_ICON: char = R::SCROLL_LEFT_ICON;
    const SCROLL_RIGHT_ICON: char = R::SCROLL_RIGHT_ICON;
    const ICED_LOGO: char = R::ICED_LOGO;

    fn default_font(&self) -> Self::Font {
        self.inner.default_font()
    }

    fn default_size(&self) -> Pixels {
        self.inner.default_size()
    }

    fn fill_paragraph(&mut self, paragraph: &Self::Paragraph, position: Point, color: Color, clip_bounds: Rectangle) {
        self.record(paragraph.font());
        self.inner.fill_paragraph(paragraph, position, color, clip_bounds);
    }

    fn fill_editor(&mut self, editor: &Self::Editor, position: Point, color: Color, clip_bounds: Rectangle) {
        self.inner.fill_editor(editor, position, color, clip_bounds);
    }

    fn fill_text(&mut self, t: text::Text<String, Self::Font>, position: Point, color: Color, clip_bounds: Rectangle) {
        self.record(t.font);
        self.inner.fill_text(t, position, color, clip_bounds);
    }
}

/// Lays out and draws `element` at `size` using `FontAuditRenderer<R>`, then validates every [`Font`] actually
/// requested during rendering against [`crate::check_builtin_font`].
///
/// Returns `Ok(requested_fonts)` when every rendered text item resolved to a compiled-in face (with no host/system
/// fonts loaded), or `Err(errors)` listing every unknown/unregistered family or host-font violation.
pub fn audit_rendered_fonts<M, R: UiRenderer>(
    element: Element<'_, M, Theme, FontAuditRenderer<R>>,
    size: Size,
    inner: R,
) -> Result<Vec<Font>, Vec<String>> {
    let mut renderer = FontAuditRenderer::new(inner);
    let cache = iced_runtime::user_interface::Cache::default();
    let mut ui = iced_runtime::UserInterface::build(element, size, cache, &mut renderer);
    ui.draw(&mut renderer, &Theme::Dark, &renderer::Style::default(), mouse::Cursor::Unavailable);

    let requested = renderer.requested_fonts().to_vec();
    let mut errors = Vec::new();
    for &font in &requested {
        if let Err(err) = crate::check_builtin_font(font) {
            errors.push(err);
        }
    }
    if errors.is_empty() {
        Ok(requested)
    } else {
        Err(errors)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use iced_core::font::Weight;

    fn tiny_skia() -> iced_tiny_skia::Renderer {
        iced_tiny_skia::Renderer::new(Font::with_name("Liberation Sans"), Pixels(14.0))
    }

    #[test]
    fn unknown_font_family_fails_render_time_audit() {
        let _guard = crate::font_tests::font_test_lock();
        crate::load_test_fonts();
        let size = Size::new(200.0, 40.0);

        for bad in ["NoSuchFontFamily", "Arial", "Segoe UI"] {
            let el: Element<'_, (), Theme, FontAuditRenderer<iced_tiny_skia::Renderer>> =
                iced_widget::text("Hello").font(Font::with_name(bad)).size(14.0).into();
            let err = audit_rendered_fonts(el, size, tiny_skia())
                .expect_err(&format!("rendering with unknown family {bad:?} must fail"));
            assert!(err.iter().any(|e| e.contains(bad)), "expected error mentioning {bad:?}, got {err:?}");
        }

        // PlacedText with an unknown family must also fail the render-time audit.
        let metrics = crate::LineMetrics { ascent_em: 0.9, descent_em: 0.2 };
        let placed = crate::PlacedText::new(
            vec![crate::PlacedGlyph { ch: 'A', x: 0.0, baseline: 12.0 }],
            Font::with_name("Arial"),
            14.0,
            metrics,
            Color::WHITE,
        );
        let el: Element<'_, (), Theme, FontAuditRenderer<iced_tiny_skia::Renderer>> = placed.into();
        let err = audit_rendered_fonts(el, size, tiny_skia()).expect_err("PlacedText with Arial must fail");
        assert!(err.iter().any(|e| e.contains("Arial")), "unexpected errors: {err:?}");
    }

    #[test]
    fn builtin_font_families_pass_render_time_audit() {
        let _guard = crate::font_tests::font_test_lock();
        crate::load_test_fonts();
        let size = Size::new(200.0, 60.0);

        let sans_bold =
            Font { family: iced_core::font::Family::Name("Liberation Sans"), weight: Weight::Bold, ..Font::DEFAULT };
        let serif = Font::with_name("Liberation Serif");
        let el: Element<'_, (), Theme, FontAuditRenderer<iced_tiny_skia::Renderer>> = iced_widget::column![
            iced_widget::text("Title").font(serif).size(16.0),
            iced_widget::text("Body").font(sans_bold).size(12.0),
        ]
        .into();

        let requested = audit_rendered_fonts(el, size, tiny_skia()).expect("built-in families must pass");
        assert!(requested.contains(&serif));
        assert!(requested.contains(&sans_bold));
    }
}
