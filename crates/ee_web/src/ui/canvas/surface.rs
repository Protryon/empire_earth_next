//! Iced's desktop renderer targets a transparent WebGPU surface. The
//! browser composites the completed image into the visible canvas.
use crate::gpu::Graphics;
use iced_core::{Font, Pixels};
use wasm_bindgen::JsCast;
use web_sys::HtmlCanvasElement;
use wgpu as w;

pub(super) struct Surface {
    pub graphics: Graphics,
    pub canvas: HtmlCanvasElement,
    target: w::Surface<'static>,
    config: w::SurfaceConfiguration,
}

impl Surface {
    pub fn new(g: &Graphics) -> Option<(Self, ee_iced::Renderer)> {
        let canvas: HtmlCanvasElement =
            web_sys::window()?.document()?.create_element("canvas").ok()?.dyn_into().ok()?;
        let target = g.instance.create_surface(w::SurfaceTarget::Canvas(canvas.clone())).ok()?;
        let mut config = g.config(&target, 1, 1)?;
        // No frame has been configured yet.
        config.width = 0;
        // wgpu 27 only advertises Opaque on browsers. Its WebGPU backend
        // also maps PreMultiplied to the transparent canvas mode we need.
        config.alpha_mode = w::CompositeAlphaMode::PreMultiplied;
        let engine = ee_iced::iced_renderer::wgpu::Engine::new(
            &g.adapter,
            g.device.clone(),
            g.queue.clone(),
            config.format,
            None,
            iced_graphics::Shell::headless(),
        );
        let renderer = ee_iced::Renderer::new(engine, Font::DEFAULT, Pixels(16.0));
        Some((Self { graphics: g.clone(), canvas, target, config }, renderer))
    }

    pub fn frame(&mut self, w: u32, h: u32) -> Option<(w::SurfaceTexture, w::TextureView, w::TextureFormat)> {
        if (w, h) != (self.config.width, self.config.height) {
            // wgpu configures the underlying canvas dimensions too.
            self.config.width = w;
            self.config.height = h;
            self.target.configure(&self.graphics.device, &self.config);
        }
        let frame = self.target.get_current_texture().ok()?;
        let view = frame.texture.create_view(&Default::default());
        Some((frame, view, self.config.format))
    }
}
