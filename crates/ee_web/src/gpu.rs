//! The browser owns the drawing surface. Both clients use the same map pass.
use crate::scene::DrawList;
pub use ee_play::gpu::Image;
use wasm_bindgen::JsValue;
use web_sys::HtmlCanvasElement;
use wgpu as w;

pub struct Gpu {
    device: w::Device,
    surface: w::Surface<'static>,
    config: w::SurfaceConfiguration,
    pass: ee_play::gpu::Gpu,
    pub backend: &'static str,
}

impl Gpu {
    pub async fn new(canvas: HtmlCanvasElement, gl: bool) -> Result<Self, JsValue> {
        let (width, height) = (canvas.width().max(1), canvas.height().max(1));
        let instance = w::util::new_instance_with_webgpu_detection(&w::InstanceDescriptor {
            backends: if gl { w::Backends::GL } else { w::Backends::GL | w::Backends::BROWSER_WEBGPU },
            ..Default::default()
        })
        .await;
        let surface = instance.create_surface(w::SurfaceTarget::Canvas(canvas)).map_err(|e| e.to_string())?;
        let adapter = instance
            .request_adapter(&w::RequestAdapterOptions { compatible_surface: Some(&surface), ..Default::default() })
            .await
            .map_err(|e| e.to_string())?;
        let backend = match adapter.get_info().backend {
            w::Backend::Gl => "WebGL 2",
            _ => "WebGPU",
        };
        let (device, queue) = adapter
            .request_device(&w::DeviceDescriptor {
                required_limits: w::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits()),
                ..Default::default()
            })
            .await
            .map_err(|e| e.to_string())?;
        let mut config = surface.get_default_config(&adapter, width, height).ok_or("No compatible drawing surface")?;
        if let Some(format) = surface.get_capabilities(&adapter).formats.into_iter().find(|f| !f.is_srgb()) {
            config.format = format;
        }
        surface.configure(&device, &config);
        let pass = ee_play::gpu::Gpu::new(&device, &queue, config.format, (width, height));
        Ok(Self { device, surface, config, pass, backend })
    }

    pub fn resize(&mut self, w: u32, h: u32) {
        if (w, h) != (self.config.width, self.config.height) && w > 0 && h > 0 {
            self.config.width = w;
            self.config.height = h;
            self.surface.configure(&self.device, &self.config);
            self.pass.resize((w, h));
        }
    }
    pub fn image(&self, width: u32, height: u32, rgba: &[u8]) -> Image {
        self.pass.image(width, height, rgba)
    }
    pub fn draw<'a>(
        &mut self,
        list: &DrawList,
        sampling: ee_base::texture::TerrainSampler,
        image: impl FnMut(&str) -> Option<&'a Image>,
    ) -> Result<bool, JsValue> {
        let frame = match self.surface.get_current_texture() {
            Ok(f) => f,
            Err(w::SurfaceError::Lost | w::SurfaceError::Outdated) => {
                self.surface.configure(&self.device, &self.config);
                return Ok(false);
            }
            Err(w::SurfaceError::Timeout) => return Ok(false),
            Err(e) => return Err(e.to_string().into()),
        };
        let view = frame.texture.create_view(&Default::default());
        self.pass.draw(&view, list, sampling, image);
        frame.present();
        Ok(true)
    }
}
