//! Compose stretched button and tile spans before handing them to
//! iced_tiny_skia. Its raster pipeline truncates x / scale and y / scale
//! independently for each image, even with snapped destination bounds.

use super::Slices;
use iced_core::{
    image::{FilterMethod, Handle, Id},
    Rectangle,
};
use std::cell::RefCell;
use tiny_skia::{ColorU8, FilterQuality, Pixmap, PixmapPaint, Transform};

struct Cached {
    images: [Id; 3],
    widths: [u32; 3],
    handle: Handle,
}

/// One image per widget, reused while its skin, press state and layout stay the same.
#[derive(Default)]
pub(super) struct Frame(RefCell<Option<Cached>>);

impl Frame {
    pub(super) fn get(&self, slices: &Slices, widths: [f32; 3]) -> Option<Handle> {
        // Some buttons (such as medallions) are already one whole picture.
        if widths.iter().filter(|&&w| w > 0.).count() < 2 {
            return None;
        }
        let parts = [&slices.left, &slices.middle, &slices.right];
        let images = parts.map(Handle::id);
        let widths = widths.map(|w| w as u32);
        let mut cached = self.0.borrow_mut();
        if let Some(frame) = cached.as_ref() {
            if frame.images == images && frame.widths == widths {
                return Some(frame.handle.clone());
            }
        }

        // Keep the texture's original rows. Iced scales them once, across the
        // entire frame. The horizontal scale is integral for exact placement.
        let Handle::Rgba { height, .. } = &slices.middle else { return None };
        let density = (*height as f32 / slices.height).max(1.) as u32;
        let width = widths.into_iter().try_fold(0u32, u32::checked_add)?.checked_mul(density)?;
        let mut frame = Pixmap::new(width, *height)?;
        let paint = PixmapPaint { quality: FilterQuality::Bilinear, ..Default::default() };
        let mut x = 0;
        for (part, span) in parts.into_iter().zip(widths) {
            if span == 0 {
                continue;
            }
            let source = read(part)?;
            let span = span * density;
            let transform = Transform::from_scale(span as f32 / source.width() as f32, 1.).post_translate(x as f32, 0.);
            frame.draw_pixmap(0, 0, source.as_ref(), &paint, transform, None);
            x += span;
        }
        let handle = finish(frame);
        *cached = Some(Cached { images, widths, handle: handle.clone() });
        Some(handle)
    }
}

fn read(handle: &Handle) -> Option<Pixmap> {
    let Handle::Rgba { width, height, pixels, .. } = handle else { return None };
    let mut source = Pixmap::new(*width, *height)?;
    for (to, &[r, g, b, a]) in source.pixels_mut().iter_mut().zip(pixels.as_chunks::<4>().0) {
        *to = ColorU8::from_rgba(r, g, b, a).premultiply();
    }
    Some(source)
}

fn finish(frame: Pixmap) -> Handle {
    let pixels: Vec<_> = frame
        .pixels()
        .iter()
        .flat_map(|pixel| {
            let c = pixel.demultiply();
            [c.red(), c.green(), c.blue(), c.alpha()]
        })
        .collect();
    Handle::from_rgba(frame.width(), frame.height(), pixels)
}

struct Repeats {
    source: Id,
    bounds: Rectangle,
    repeat: [f32; 2],
    filter: FilterMethod,
    cached: Handle,
}

#[derive(Default)]
pub(super) struct Tiles(RefCell<Option<Repeats>>);

impl Tiles {
    /// Compose the snapped repeats once. This also clips the fractional
    /// final tile to the widget before the software renderer places it.
    pub(super) fn fit(
        &self,
        handle: &Handle,
        filter: FilterMethod,
        bounds: Rectangle,
        repeat: [f32; 2],
        tiles: impl Iterator<Item = Rectangle>,
    ) -> Option<Handle> {
        let mut cache = self.0.borrow_mut();
        let source = handle.id();
        if let Some(entry) = cache.as_ref() {
            if entry.source == source && entry.bounds == bounds && entry.repeat == repeat && entry.filter == filter {
                return Some(entry.cached.clone());
            }
        }
        let picture = read(handle)?;
        // Preserve the source density for high resolution packs. A power
        // of two keeps the logical origin exact in source coordinates.
        let density = (picture.width() as f32 * repeat[0] / bounds.width)
            .max(picture.height() as f32 * repeat[1] / bounds.height)
            .ceil()
            .clamp(1., 4.) as u32;
        let density = density.next_power_of_two();
        let w = (bounds.width as u32).checked_mul(density)?;
        let h = (bounds.height as u32).checked_mul(density)?;
        if w.checked_mul(h)? > 16 * 1024 * 1024 {
            return None;
        }
        let mut frame = Pixmap::new(w, h)?;
        let quality = match filter {
            FilterMethod::Linear => FilterQuality::Bilinear,
            FilterMethod::Nearest => FilterQuality::Nearest,
        };
        let paint = PixmapPaint { quality, ..Default::default() };
        let scale = density as f32;
        for tile in tiles {
            let transform = Transform::from_scale(
                tile.width * scale / picture.width() as f32,
                tile.height * scale / picture.height() as f32,
            )
            .post_translate((tile.x - bounds.x) * scale, (tile.y - bounds.y) * scale);
            frame.draw_pixmap(0, 0, picture.as_ref(), &paint, transform, None);
        }
        let cached = finish(frame);
        *cache = Some(Repeats { source, bounds, repeat, filter, cached: cached.clone() });
        Some(cached)
    }
}
