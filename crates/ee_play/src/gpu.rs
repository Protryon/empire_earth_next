//! One indexed render pass, shared by desktop, WebGPU and WebGL 2.
use crate::scene::{DrawList, Vertex};
use wgpu as w;

pub struct Image(w::BindGroup);

pub struct Gpu {
    device: w::Device,
    queue: w::Queue,
    size: (u32, u32),
    format: w::TextureFormat,
    depth: w::TextureView,
    pipeline: w::RenderPipeline,
    sampler: w::Sampler,
    blank: Image,
    vertices: w::Buffer,
    indices: w::Buffer,
}

fn depth(device: &w::Device, (width, height): (u32, u32)) -> w::TextureView {
    device
        .create_texture(&w::TextureDescriptor {
            label: Some("terrain depth"),
            size: w::Extent3d { width, height, depth_or_array_layers: 1 },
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
    pub fn new(device: &w::Device, queue: &w::Queue, format: w::TextureFormat, size: (u32, u32)) -> Self {
        let depth = depth(device, size);
        let pipeline = pipeline(device, format);
        let sampler = device.create_sampler(&w::SamplerDescriptor {
            address_mode_u: w::AddressMode::Repeat,
            address_mode_v: w::AddressMode::Repeat,
            min_filter: w::FilterMode::Linear,
            mag_filter: w::FilterMode::Linear,
            ..Default::default()
        });
        let blank = upload(device, queue, &pipeline.get_bind_group_layout(0), &sampler, 1, 1, &[255; 4]);
        let vertices = buffer(device, w::BufferUsages::VERTEX, 1 << 20);
        let indices = buffer(device, w::BufferUsages::INDEX, 1 << 18);
        Self {
            device: device.clone(),
            queue: queue.clone(),
            size,
            format,
            depth,
            pipeline,
            sampler,
            blank,
            vertices,
            indices,
        }
    }

    pub fn matches(&self, device: &w::Device, format: w::TextureFormat) -> bool {
        &self.device == device && self.format == format
    }

    pub fn resize(&mut self, size: (u32, u32)) {
        if self.size != size && size.0 != 0 && size.1 != 0 {
            self.size = size;
            self.depth = depth(&self.device, size);
        }
    }
    pub fn image(&self, width: u32, height: u32, rgba: &[u8]) -> Image {
        upload(&self.device, &self.queue, &self.pipeline.get_bind_group_layout(0), &self.sampler, width, height, rgba)
    }
    pub fn draw<'a>(
        &mut self,
        view: &w::TextureView,
        list: &DrawList,
        mut image: impl FnMut(&str) -> Option<&'a Image>,
    ) {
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
        let mut encoder = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&w::RenderPassDescriptor {
                label: Some("map and selection"),
                color_attachments: &[Some(w::RenderPassColorAttachment {
                    view,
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
    }
}
