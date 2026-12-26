//! One graphics device for the world and Iced on hardware WebGPU. On a
//! software adapter or WebGL 2 the same Iced screens render on the CPU.
use crate::scene::DrawList;
pub use ee_play::gpu::Image;
use wasm_bindgen::prelude::*;
use web_sys::HtmlCanvasElement;
use wgpu as w;

#[wasm_bindgen]
pub struct Display {
    graphics: Option<Graphics>,
    fallback_adapter: bool,
}

impl Display {
    pub(crate) fn iced(&self) -> Option<&Graphics> {
        self.graphics.as_ref().filter(|_| !self.fallback_adapter)
    }
}

#[derive(Clone)]
pub(crate) struct Graphics {
    pub instance: w::Instance,
    pub adapter: w::Adapter,
    pub device: w::Device,
    pub queue: w::Queue,
}

impl Graphics {
    async fn request(instance: w::Instance, surface: Option<&w::Surface<'_>>) -> Result<Self, JsValue> {
        let adapter = instance
            .request_adapter(&w::RequestAdapterOptions { compatible_surface: surface, ..Default::default() })
            .await
            .map_err(|e| e.to_string())?;
        let (device, queue) = adapter
            .request_device(&w::DeviceDescriptor {
                required_limits: w::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits()),
                ..Default::default()
            })
            .await
            .map_err(|e| e.to_string())?;
        Ok(Self { instance, adapter, device, queue })
    }

    pub fn config(&self, surface: &w::Surface<'_>, width: u32, height: u32) -> Option<w::SurfaceConfiguration> {
        let mut config = surface.get_default_config(&self.adapter, width, height)?;
        if let Some(format) = surface.get_capabilities(&self.adapter).formats.into_iter().find(|f| !f.is_srgb()) {
            config.format = format;
        }
        Some(config)
    }
}

#[wasm_bindgen]
pub async fn display(webgpu: bool, fallback_adapter: bool) -> Display {
    let graphics = if webgpu {
        let instance =
            w::Instance::new(&w::InstanceDescriptor { backends: w::Backends::BROWSER_WEBGPU, ..Default::default() });
        Graphics::request(instance, None).await.ok()
    } else {
        None
    };
    Display { graphics, fallback_adapter }
}

pub struct Gpu {
    device: w::Device,
    surface: w::Surface<'static>,
    config: w::SurfaceConfiguration,
    pass: ee_play::gpu::Gpu,
    pub backend: &'static str,
}

impl Gpu {
    pub async fn new(canvas: HtmlCanvasElement, display: &Display) -> Result<Self, JsValue> {
        let (width, height) = (canvas.width().max(1), canvas.height().max(1));
        let create = |instance: &w::Instance| {
            instance.create_surface(w::SurfaceTarget::Canvas(canvas)).map_err(|e| e.to_string())
        };
        let (graphics, surface, backend) = if let Some(g) = &display.graphics {
            (g.clone(), create(&g.instance)?, "WebGPU")
        } else {
            let instance = w::Instance::new(&w::InstanceDescriptor { backends: w::Backends::GL, ..Default::default() });
            let surface = create(&instance)?;
            (Graphics::request(instance, Some(&surface)).await?, surface, "WebGL 2")
        };
        let config = graphics.config(&surface, width, height).ok_or("No compatible drawing surface")?;
        let Graphics { device, queue, .. } = graphics;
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
