//! One indexed render pass, shared by desktop, WebGPU and WebGL 2.
use crate::scene::{DrawList, Vertex, SHADOWS};
use ee_base::texture::{half_rgba, TerrainSampler};
use wgpu as w;

pub struct Image(w::BindGroup);

pub struct Gpu {
    device: w::Device,
    queue: w::Queue,
    size: (u32, u32),
    format: w::TextureFormat,
    depth: w::TextureView,
    pipeline: w::RenderPipeline,
    terrain: w::RenderPipeline,
    shadows: w::RenderPipeline,
    sampling: Option<(TerrainSampler, [w::BindGroup; 2])>,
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

/// All passes share texture and sampler bind groups. A shadow tests depth
/// against the terrain but never hides a unit or its selection ring.
fn pipelines(device: &w::Device, format: w::TextureFormat) -> [w::RenderPipeline; 3] {
    let slot =
        |binding, ty| w::BindGroupLayoutEntry { binding, visibility: w::ShaderStages::FRAGMENT, ty, count: None };
    let images = device.create_bind_group_layout(&w::BindGroupLayoutDescriptor {
        label: Some("Map images"),
        entries: &[slot(
            0,
            w::BindingType::Texture {
                sample_type: w::TextureSampleType::Float { filterable: true },
                view_dimension: w::TextureViewDimension::D2,
                multisampled: false,
            },
        )],
    });
    let sampling = device.create_bind_group_layout(&w::BindGroupLayoutDescriptor {
        label: Some("Map filtering"),
        entries: &[
            slot(0, w::BindingType::Sampler(w::SamplerBindingType::Filtering)),
            slot(
                1,
                w::BindingType::Buffer {
                    ty: w::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: w::BufferSize::new(16),
                },
            ),
        ],
    });
    let layout = device.create_pipeline_layout(&w::PipelineLayoutDescriptor {
        label: Some("Map passes"),
        bind_group_layouts: &[&images, &sampling],
        push_constant_ranges: &[],
    });
    let module = device.create_shader_module(w::ShaderModuleDescriptor {
        label: Some("native map"),
        source: w::ShaderSource::Wgsl(include_str!("scene.wgsl").into()),
    });
    let passes = [("Skirmish", "fs", true), ("Opaque terrain", "terrain", true), ("Ground shadows", "shadow", false)];
    passes.map(|(label, fragment, depth_write_enabled)| {
        device.create_render_pipeline(&w::RenderPipelineDescriptor {
            label: Some(label),
            layout: Some(&layout),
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
                depth_write_enabled,
                depth_compare: w::CompareFunction::LessEqual,
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(w::FragmentState {
                module: &module,
                entry_point: Some(fragment),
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
    })
}

fn upload(
    device: &w::Device,
    queue: &w::Queue,
    layout: &w::BindGroupLayout,
    width: u32,
    height: u32,
    rgba: &[u8],
) -> Image {
    let size = w::Extent3d { width, height, depth_or_array_layers: 1 };
    let pic = device.create_texture(&w::TextureDescriptor {
        label: Some("material"),
        size,
        mip_level_count: size.max_mips(w::TextureDimension::D2),
        sample_count: 1,
        dimension: w::TextureDimension::D2,
        format: w::TextureFormat::Rgba8Unorm,
        usage: w::TextureUsages::TEXTURE_BINDING | w::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let mut level = 0;
    let (mut w, mut h) = (width, height);
    let mut lower = Vec::new();
    loop {
        let pixels = if level == 0 { rgba } else { &lower };
        queue.write_texture(
            w::TexelCopyTextureInfo { mip_level: level, ..pic.as_image_copy() },
            pixels,
            w::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: Some(h) },
            w::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
        if w == 1 && h == 1 {
            break;
        }
        (w, h, lower) = half_rgba(w, h, pixels);
        level += 1;
    }
    let view = pic.create_view(&Default::default());
    Image(device.create_bind_group(&w::BindGroupDescriptor {
        label: None,
        layout,
        entries: &[w::BindGroupEntry { binding: 0, resource: w::BindingResource::TextureView(&view) }],
    }))
}

/// Terrain is clamped per tile. The unit materials can repeat over their
/// mesh. Keep samplers separate from images so applying a setting doesn't
/// reload textures or invalidate streaming requests.
fn samplers(
    device: &w::Device,
    queue: &w::Queue,
    pipeline: &w::RenderPipeline,
    plan: TerrainSampler,
) -> [w::BindGroup; 2] {
    [w::AddressMode::Repeat, w::AddressMode::ClampToEdge].map(|mode| {
        let sampler = device.create_sampler(&w::SamplerDescriptor {
            address_mode_u: mode,
            address_mode_v: mode,
            min_filter: w::FilterMode::Linear,
            mag_filter: w::FilterMode::Linear,
            mipmap_filter: if plan.mip_linear { w::FilterMode::Linear } else { w::FilterMode::Nearest },
            anisotropy_clamp: plan.anisotropy,
            ..Default::default()
        });
        let bias = if mode == w::AddressMode::ClampToEdge { plan.lod_bias } else { 0. };
        // Use the same unmapped uploads as geometry. A backend can
        // refuse even a tiny mapped allocation during a texture change.
        let levels = [bias, 0., 0., 0.];
        let options = device.create_buffer(&w::BufferDescriptor {
            label: Some("Material sampling"),
            size: size_of_val(&levels) as u64,
            usage: w::BufferUsages::UNIFORM | w::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.write_buffer(&options, 0, bytemuck::cast_slice(&levels));
        device.create_bind_group(&w::BindGroupDescriptor {
            label: None,
            layout: &pipeline.get_bind_group_layout(1),
            entries: &[
                w::BindGroupEntry { binding: 0, resource: w::BindingResource::Sampler(&sampler) },
                w::BindGroupEntry { binding: 1, resource: options.as_entire_binding() },
            ],
        })
    })
}

impl Gpu {
    pub fn new(device: &w::Device, queue: &w::Queue, format: w::TextureFormat, size: (u32, u32)) -> Self {
        let depth = depth(device, size);
        let [pipeline, terrain, shadows] = pipelines(device, format);
        let blank = upload(device, queue, &pipeline.get_bind_group_layout(0), 1, 1, &[255; 4]);
        let vertices = buffer(device, w::BufferUsages::VERTEX, 1 << 20);
        let indices = buffer(device, w::BufferUsages::INDEX, 1 << 18);
        Self {
            device: device.clone(),
            queue: queue.clone(),
            size,
            format,
            depth,
            pipeline,
            terrain,
            shadows,
            sampling: None,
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
        upload(&self.device, &self.queue, &self.pipeline.get_bind_group_layout(0), width, height, rgba)
    }
    pub fn draw<'a>(
        &mut self,
        view: &w::TextureView,
        list: &DrawList,
        sampling: TerrainSampler,
        mut image: impl FnMut(&str) -> Option<&'a Image>,
    ) {
        if self.sampling.as_ref().is_none_or(|(current, _)| *current != sampling) {
            self.sampling = Some((sampling, samplers(&self.device, &self.queue, &self.pipeline, sampling)));
        }
        let (_, samplers) = self.sampling.as_ref().unwrap();
        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        let mut spans = Vec::new();
        for ((phase, key), batch) in list {
            if batch.indices.is_empty() {
                continue;
            }
            let base = vertices.len() as u32;
            let start = indices.len() as u32;
            vertices.extend_from_slice(&batch.vertices);
            indices.extend(batch.indices.iter().map(|i| i + base));
            spans.push((*phase, key, batch.ignore_file_alpha, start..indices.len() as u32));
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
            pass.set_vertex_buffer(0, self.vertices.slice(..));
            pass.set_index_buffer(self.indices.slice(..), w::IndexFormat::Uint32);
            let mut previous = None;
            for (phase, key, opaque, range) in spans {
                let shadow = phase == SHADOWS;
                let ground = phase <= SHADOWS;
                // An unstreamed shadow has no opaque substitute.
                let texture = match image(key) {
                    Some(t) => t,
                    None if shadow => continue,
                    None => &self.blank,
                };
                if previous != Some((ground, shadow, opaque)) {
                    pass.set_pipeline(if shadow {
                        &self.shadows
                    } else if opaque {
                        &self.terrain
                    } else {
                        &self.pipeline
                    });
                    pass.set_bind_group(1, &samplers[usize::from(ground)], &[]);
                    previous = Some((ground, shadow, opaque));
                }
                pass.set_bind_group(0, &texture.0, &[]);
                pass.draw_indexed(range, 0, 0..1);
            }
        }
        self.queue.submit([encoder.finish()]);
    }
}
