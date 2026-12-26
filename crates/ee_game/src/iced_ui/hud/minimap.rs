//! The mini map's picture and what is drawn over it.

use super::*;

/// Clean seam between the HUD minimap widget and its pixel/texture producer.
///
/// In live wgpu rendering, [`MinimapSource::GpuView`] binds `Renderer::minimap()`'s persistent
/// `wgpu::TextureView` directly into `iced_wgpu`'s render pass with zero GPU readback.
/// In CPU `iced_tiny_skia` golden tests (and software fallbacks), [`MinimapSource::CpuPixels`] or
/// [`MinimapSource::GpuTexture`] provides an `image::Handle`.
#[derive(Clone, Debug, Default)]
pub enum MinimapSource {
    /// No map pixels yet (draws black fog-of-war).
    #[default]
    Empty,
    /// CPU-composited top-down RGBA8 pixels (`width * height * 4` bytes).
    CpuPixels { width: u32, height: u32, pixels: Vec<u8> },
    /// Pre-built iced `image::Handle` (used by unit tests / CPU fallback).
    GpuTexture(image::Handle),
    /// Shared `wgpu::TextureView` from `Renderer::minimap()` (zero GPU readback under `iced_wgpu`).
    GpuView { view: Arc<wgpu::TextureView>, revision: u64 },
}

impl PartialEq for MinimapSource {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Empty, Self::Empty) => true,
            (
                Self::CpuPixels { width: w1, height: h1, pixels: p1 },
                Self::CpuPixels { width: w2, height: h2, pixels: p2 },
            ) => w1 == w2 && h1 == h2 && p1 == p2,
            (Self::GpuTexture(a), Self::GpuTexture(b)) => a == b,
            (Self::GpuView { revision: r1, .. }, Self::GpuView { revision: r2, .. }) => r1 == r2,
            _ => false,
        }
    }
}

impl MinimapSource {
    /// Converts this source into an iced [`image::Handle`] for CPU/fallback rendering.
    pub fn to_handle(&self) -> Option<image::Handle> {
        match self {
            Self::Empty | Self::GpuView { .. } => None,
            Self::CpuPixels { width, height, pixels }
                if *width > 0 && *height > 0 && pixels.len() == (*width as usize) * (*height as usize) * 4 =>
            {
                Some(image::Handle::from_rgba(*width, *height, pixels.clone()))
            }
            Self::CpuPixels { .. } => None,
            Self::GpuTexture(h) => Some(h.clone()),
        }
    }

    /// Returns the shared `wgpu::TextureView` and revision when backed by a zero-readback GPU texture.
    pub fn gpu_view(&self) -> Option<(&wgpu::TextureView, u64)> {
        match self {
            Self::GpuView { view, revision } => Some((view.as_ref(), *revision)),
            _ => None,
        }
    }
}

/// Live minimap frame snapshot (pixels/texture + 4 normalized camera viewport trapezoid lines).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MinimapSnapshot {
    pub source: MinimapSource,
    /// Four line segments `[x0, y0, x1, y1]` in normalized `[0..1]` minimap coordinates.
    pub camera_lines: [[f32; 4]; 4],
    pub show_camera_lines: bool,
    /// The current ping is independent of the cached terrain and units texture.
    pub flare: Option<ee_iced::hud_widgets::MinimapFlare>,
}

impl MinimapSnapshot {
    /// GPU textures arrive on a separate channel. Keep the previous image and camera
    /// while still advancing or clearing the UI ping on every editor update.
    #[cfg(not(target_os = "unknown"))]
    pub(in crate::iced_ui) fn refresh(&mut self, next: Self) {
        if next.source.to_handle().is_some() || next.source.gpu_view().is_some() {
            *self = next;
        } else {
            self.flare = next.flare;
        }
    }

    /// Builds a zero-readback minimap snapshot directly from `Renderer::minimap()`'s persistent `wgpu::TextureView`.
    /// When `gpu_composited_lines` is `true`, the GPU shader already drew the camera trapezoid into the texture, so
    /// CPU line drawing is disabled to avoid double-drawing.
    #[cfg(not(target_os = "unknown"))]
    pub fn from_gpu_view(
        view: wgpu::TextureView,
        revision: u64,
        camera_lines: [[f32; 4]; 4],
        gpu_composited_lines: bool,
    ) -> Self {
        Self {
            source: MinimapSource::GpuView { view: Arc::new(view), revision },
            camera_lines,
            show_camera_lines: !gpu_composited_lines,
            flare: None,
        }
    }

    /// Whether the interface draws `next` by the very calls it draws this one by: both sample the same texture, whose
    /// texels the renderer replaces and into which it draws the camera's outline (several times a second in a match).
    pub(super) fn same_drawing(&self, next: &Self) -> bool {
        let (Some((old, _)), Some((new, _))) = (self.source.gpu_view(), next.source.gpu_view()) else { return false };
        old == new && !self.show_camera_lines && !next.show_camera_lines && self.flare == next.flare
    }

    /// Builds a minimap snapshot from RGBA8 pixels (used by CPU/golden tests).
    pub fn from_gpu_readback(
        width: u32,
        height: u32,
        rgba: Vec<u8>,
        camera_lines: [[f32; 4]; 4],
        gpu_composited_lines: bool,
    ) -> Self {
        if width == 0 || height == 0 || rgba.len() != (width as usize) * (height as usize) * 4 {
            return Self::default();
        }
        Self {
            source: MinimapSource::GpuTexture(image::Handle::from_rgba(width, height, rgba)),
            camera_lines,
            show_camera_lines: !gpu_composited_lines,
            flare: None,
        }
    }
}
