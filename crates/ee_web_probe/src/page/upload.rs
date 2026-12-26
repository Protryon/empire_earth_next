//! Large images bypass iced's synchronous atlas upload. Keep the old picture
//! live until the last row of the replacement has been queued.
use super::targets::FrameTargets;
use crate::download::Decoded;
use iced_core::image::Handle;
use wasm_bindgen::JsValue;
use wasm_bindgen_futures::JsFuture;
use web_sys::AbortSignal;

const BUDGET: u32 = 4 << 20;

pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub writes: u32,
    image: Image,
}

enum Image {
    Small(Handle),
    Large(wgpu::BindGroup),
}

impl Picture {
    pub fn handle(&self) -> Option<Handle> {
        match &self.image {
            Image::Small(handle) => Some(handle.clone()),
            Image::Large(_) => None,
        }
    }
}

const PREVIEW: &str = r#"
@group(0) @binding(0) var picture: texture_2d<f32>;
@group(0) @binding(1) var filtering: sampler;
struct Vertex {
    @builtin(position) position: vec4f,
    @location(0) uv: vec2f,
}
@vertex fn vs(@builtin(vertex_index) i: u32) -> Vertex {
    let uv = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
    return Vertex(vec4f(uv.x * 2. - 1., 1. - uv.y * 2., 0., 1.), uv);
}
@fragment fn fs(v: Vertex) -> @location(0) vec4f {
    return textureSample(picture, filtering, v.uv);
}
"#;

#[derive(Clone)]
pub struct Uploader {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::RenderPipeline,
    sampler: wgpu::Sampler,
}

impl Uploader {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("streamed preview"),
            source: wgpu::ShaderSource::Wgsl(PREVIEW.into()),
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("streamed preview"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            depth_stencil: None,
            primitive: Default::default(),
            multisample: Default::default(),
            multiview: None,
            cache: None,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        Self { device: device.clone(), queue: queue.clone(), pipeline, sampler }
    }

    pub async fn upload(&self, decoded: Decoded, signal: &AbortSignal) -> Result<Picture, JsValue> {
        let Decoded { width, height, rgba } = decoded;
        if signal.aborted() {
            return Err("cancelled".into());
        }
        if rgba.length() <= BUDGET {
            let image = Image::Small(Handle::from_rgba(width, height, rgba.to_vec()));
            return Ok(Picture { width, height, writes: 1, image });
        }
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("streamed preview"),
            size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let stride = width * 4;
        let rows = BUDGET / stride;
        let mut scratch = vec![0; (rows * stride) as usize];
        let window = web_sys::window().ok_or("no window")?;
        for y in (0..height).step_by(rows as usize) {
            JsFuture::from(js_sys::Promise::new(&mut |resolve, reject| {
                if let Err(e) = window.request_animation_frame(&resolve) {
                    let _ = reject.call1(&JsValue::UNDEFINED, &e);
                }
            }))
            .await?;
            if signal.aborted() {
                return Err("cancelled".into());
            }
            let count = rows.min(height - y);
            let chunk = &mut scratch[..(stride * count) as usize];
            rgba.subarray(y * stride, (y + count) * stride).copy_to(chunk);
            self.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d { x: 0, y, z: 0 },
                    aspect: wgpu::TextureAspect::All,
                },
                chunk,
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(stride), rows_per_image: Some(count) },
                wgpu::Extent3d { width, height: count, depth_or_array_layers: 1 },
            );
            self.queue.submit([]);
        }
        let view = texture.create_view(&Default::default());
        let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("streamed preview"),
            layout: &self.pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.sampler) },
            ],
        });
        Ok(Picture { width, height, writes: height.div_ceil(rows), image: Image::Large(group) })
    }

    pub fn draw(&self, picture: &Picture, targets: &FrameTargets<'_>) {
        let Image::Large(group) = &picture.image else { return };
        let scale = targets.physical.1 as f32 / targets.logical.1 as f32;
        let fit = 224.0 * scale / picture.width.max(picture.height) as f32;
        let (w, h) = (picture.width as f32 * fit, picture.height as f32 * fit);
        let center = 144.0 * scale;
        targets.draw_over(|pass| {
            pass.set_viewport(center - w * 0.5, center - h * 0.5, w, h, 0., 1.);
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, group, &[]);
            pass.draw(0..3, 0..1);
        });
    }
}
