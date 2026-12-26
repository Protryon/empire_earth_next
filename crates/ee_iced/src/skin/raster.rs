//! Fit the three parts in one raster before handing the button to iced_tiny_skia.
//! Its raster pipeline truncates x / scale to an integer. A stretched middle
//! therefore moves relative to its caps, even with snapped destination bounds.

use super::Slices;
use iced_core::image::{Handle, Id};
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
            let Handle::Rgba { width, height, pixels, .. } = part else { return None };
            let mut source = Pixmap::new(*width, *height)?;
            for (to, &[r, g, b, a]) in source.pixels_mut().iter_mut().zip(pixels.as_chunks::<4>().0) {
                *to = ColorU8::from_rgba(r, g, b, a).premultiply();
            }
            let span = span * density;
            let transform = Transform::from_scale(span as f32 / *width as f32, 1.).post_translate(x as f32, 0.);
            frame.draw_pixmap(0, 0, source.as_ref(), &paint, transform, None);
            x += span;
        }
        let pixels: Vec<_> = frame
            .pixels()
            .iter()
            .flat_map(|pixel| {
                let c = pixel.demultiply();
                [c.red(), c.green(), c.blue(), c.alpha()]
            })
            .collect();
        let handle = Handle::from_rgba(width, *height, pixels);
        *cached = Some(Cached { images, widths, handle: handle.clone() });
        Some(handle)
    }
}
