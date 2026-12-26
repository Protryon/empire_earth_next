//! One indexed render pass, shared by WebGPU and the WebGL 2 backend.
use crate::scene::{DrawList, Vertex};
use wasm_bindgen::JsValue;
use web_sys::HtmlCanvasElement;
use wgpu as w;

pub struct Image(w::BindGroup);

pub struct Gpu {
    device: w::Device,
    queue: w::Queue,
    surface: w::Surface<'static>,
    config: w::SurfaceConfiguration,
    depth: w::TextureView,
    pipeline: w::RenderPipeline,
    sampler: w::Sampler,
    blank: Image,
    vertices: w::Buffer,
    indices: w::Buffer,
    pub backend: &'static str,
}

fn depth(device: &w::Device, cfg: &w::SurfaceConfiguration) -> w::TextureView {
    device
        .create_texture(&w::TextureDescriptor {
            label: Some("terrain depth"),
            size: w::Extent3d { width: cfg.width, height: cfg.height, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: w::TextureDimension::D2,
            format: w::TextureFormat::Depth24Plus,
            usage: w::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        })
        .create_view(&Default::default())
}

fn buffer(device: &w::Device, usage: w::BufferUsages, bytes: u64) -> w::Buffer {
    device.create_buffer(&w::BufferDescriptor {
        label: None,
        size: bytes.max(256).next_power_of_two(),
        usage: usage | w::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

fn pipeline(device: &w::Device, format: w::TextureFormat) -> w::RenderPipeline {
    let module = device.create_shader_module(w::ShaderModuleDescriptor {
        label: Some("native map"),
        source: w::ShaderSource::Wgsl(include_str!("scene.wgsl").into()),
    });
    device.create_render_pipeline(&w::RenderPipelineDescriptor {
        label: Some("skirmish"),
        layout: None,
        vertex: w::VertexState {
            module: &module,
            entry_point: Some("vs"),
            compilation_options: Default::default(),
            buffers: &[w::VertexBufferLayout {
                array_stride: size_of::<Vertex>() as u64,
                step_mode: w::VertexStepMode::Vertex,
                attributes: &w::vertex_attr_array![0=>Float32x3,1=>Float32x2,2=>Float32x4],
            }],
        },
        primitive: w::PrimitiveState::default(),
        depth_stencil: Some(w::DepthStencilState {
            format: w::TextureFormat::Depth24Plus,
            depth_write_enabled: true,
            depth_compare: w::CompareFunction::LessEqual,
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: Default::default(),
        fragment: Some(w::FragmentState {
            module: &module,
            entry_point: Some("fs"),
            compilation_options: Default::default(),
            targets: &[Some(w::ColorTargetState {
                format,
                blend: Some(w::BlendState::ALPHA_BLENDING),
                write_mask: w::ColorWrites::ALL,
            })],
        }),
        multiview: None,
        cache: None,
    })
}

fn upload(
    device: &w::Device,
    queue: &w::Queue,
    layout: &w::BindGroupLayout,
    sampler: &w::Sampler,
    width: u32,
    height: u32,
    rgba: &[u8],
) -> Image {
    let size = w::Extent3d { width, height, depth_or_array_layers: 1 };
    let pic = device.create_texture(&w::TextureDescriptor {
        label: Some("material"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: w::TextureDimension::D2,
        format: w::TextureFormat::Rgba8Unorm,
        usage: w::TextureUsages::TEXTURE_BINDING | w::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    queue.write_texture(
        pic.as_image_copy(),
        rgba,
        w::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(width * 4), rows_per_image: Some(height) },
        size,
    );
    let view = pic.create_view(&Default::default());
    Image(device.create_bind_group(&w::BindGroupDescriptor {
        label: None,
        layout,
        entries: &[
            w::BindGroupEntry { binding: 0, resource: w::BindingResource::TextureView(&view) },
            w::BindGroupEntry { binding: 1, resource: w::BindingResource::Sampler(sampler) },
        ],
    }))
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
        let depth = depth(&device, &config);
        let pipeline = pipeline(&device, config.format);
        let sampler = device.create_sampler(&w::SamplerDescriptor {
            address_mode_u: w::AddressMode::Repeat,
            address_mode_v: w::AddressMode::Repeat,
            min_filter: w::FilterMode::Linear,
            mag_filter: w::FilterMode::Linear,
            ..Default::default()
        });
        let blank = upload(&device, &queue, &pipeline.get_bind_group_layout(0), &sampler, 1, 1, &[255; 4]);
        let vertices = buffer(&device, w::BufferUsages::VERTEX, 1 << 20);
        let indices = buffer(&device, w::BufferUsages::INDEX, 1 << 18);
        Ok(Self { device, queue, surface, config, depth, pipeline, sampler, blank, vertices, indices, backend })
    }

    pub fn resize(&mut self, w: u32, h: u32) {
        if (w, h) != (self.config.width, self.config.height) && w > 0 && h > 0 {
            self.config.width = w;
            self.config.height = h;
            self.surface.configure(&self.device, &self.config);
            self.depth = depth(&self.device, &self.config);
        }
    }
    pub fn image(&self, width: u32, height: u32, rgba: &[u8]) -> Image {
        upload(&self.device, &self.queue, &self.pipeline.get_bind_group_layout(0), &self.sampler, width, height, rgba)
    }
    pub fn draw<'a>(
        &mut self,
        list: &DrawList,
        mut image: impl FnMut(&str) -> Option<&'a Image>,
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
        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        let mut spans = Vec::new();
        for ((_, key), batch) in list {
            if batch.indices.is_empty() {
                continue;
            }
            let base = vertices.len() as u32;
            let start = indices.len() as u32;
            vertices.extend_from_slice(&batch.vertices);
            indices.extend(batch.indices.iter().map(|i| i + base));
            spans.push((key, start..indices.len() as u32));
        }
        for (dst, usage, src) in [
            (&mut self.vertices, w::BufferUsages::VERTEX, bytemuck::cast_slice::<_, u8>(&vertices)),
            (&mut self.indices, w::BufferUsages::INDEX, bytemuck::cast_slice::<_, u8>(&indices)),
        ] {
            if dst.size() < src.len() as u64 {
                *dst = buffer(&self.device, usage, src.len() as u64);
            }
            if !src.is_empty() {
                self.queue.write_buffer(dst, 0, src);
            }
        }
        let view = frame.texture.create_view(&Default::default());
        let mut encoder = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&w::RenderPassDescriptor {
                label: Some("map and selection"),
                color_attachments: &[Some(w::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    depth_slice: None,
                    ops: w::Operations {
                        load: w::LoadOp::Clear(w::Color { r: 0.031, g: 0.055, b: 0.078, a: 1. }),
                        store: w::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(w::RenderPassDepthStencilAttachment {
                    view: &self.depth,
                    depth_ops: Some(w::Operations { load: w::LoadOp::Clear(1.), store: w::StoreOp::Discard }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_vertex_buffer(0, self.vertices.slice(..));
            pass.set_index_buffer(self.indices.slice(..), w::IndexFormat::Uint32);
            for (key, range) in spans {
                let texture = image(key).unwrap_or(&self.blank);
                pass.set_bind_group(0, &texture.0, &[]);
                pass.draw_indexed(range, 0, 0..1);
            }
        }
        self.queue.submit([encoder.finish()]);
        frame.present();
        Ok(true)
    }
}
