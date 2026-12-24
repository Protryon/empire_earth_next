//! The effects quad-batch pass (R3.6) on the device: draws camera-facing additive sprites, ground sprites, ground
//! quads, blended sprites, and upright strips/ribbons recorded in [`super::effects::EffectDraws`].
//!
//! 3D effect models are drawn in submission order through [`super::model_pass::ModelPass`], while quad batches use
//! this lean pass (no skeletal frame-blending or directional light loop; vertex-coloured quads with ambient scaling,
//! texture stage ops, colour keying, alpha test, linear vertex fog, additive or alpha blending, and D3D7 pixel
//! centres).

use std::collections::HashMap;

use crate::gestate::{CompareFunction, CullMode};
use wgpu::util::DeviceExt;

use super::commands::FramePass;
use super::effects::{batch_uniform_words, quad_indices, EffectDraws, EFFECT_VERTEX_BYTES};
use super::model_pass::{blend_factors, compare_function, cull_face};
use super::models::{AddressMode, Blend};
use super::pipelines::Pipelines;
use super::sky::scaled_viewport;
use super::targets::{FrameTargets, DEPTH_FORMAT};
use super::terrain::TerrainSampler;
use super::textures::TextureLibrary;
use super::upload::{Upload, UploadBuffer};

const SHADER: &str = r#"
struct Batch {
    camera_inverse: mat4x4<f32>,
    camera_to_clip: mat4x4<f32>,
    pixel: vec4<f32>,      // dx, dy, lod_bias, 0
    ambient: vec4<f32>,    // r, g, b, lit
    fog: vec4<f32>,        // start, end, on, 0
    fog_color: vec4<f32>,  // r, g, b, 0
    modes: vec4<u32>,      // color_key, alpha_test_func, alpha_ref_bits, stage_flags
};
@group(0) @binding(0) var<uniform> b: Batch;
@group(1) @binding(0) var tex: texture_2d<f32>;
@group(1) @binding(1) var smp: sampler;

struct In {
    @location(0) position: vec3<f32>,
    @location(1) color: u32,
    @location(2) uv: vec2<f32>,
};

struct Out {
    @builtin(position) position: vec4<f32>,
    @location(0) color: vec4<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) fog: f32,
};

@vertex
fn vs(v: In) -> Out {
    let camera = b.camera_inverse * vec4<f32>(v.position, 1.0);
    var clip = b.camera_to_clip * vec4<f32>(camera.xyz, 1.0);
    clip.x = clip.x + b.pixel.x * clip.w;
    clip.y = clip.y - b.pixel.y * clip.w;
    // the ARGB dword's bytes are B, G, R, A
    let col = unpack4x8unorm(v.color).zyxw;
    var color = col;
    if (b.ambient.w != 0.0) {
        color = vec4<f32>(clamp(col.rgb * b.ambient.rgb, vec3<f32>(0.0), vec3<f32>(1.0)), col.a);
    }
    var fog = 1.0;
    if (b.fog.z != 0.0) {
        fog = clamp((b.fog.y - camera.y) / max(b.fog.y - b.fog.x, 1e-6), 0.0, 1.0);
    }
    return Out(clip, color, v.uv, fog);
}

fn passes(func: u32, a: f32, r: f32) -> bool {
    switch func {
        case 1u: { return false; }
        case 2u: { return a < r; }
        case 3u: { return a == r; }
        case 4u: { return a <= r; }
        case 5u: { return a > r; }
        case 6u: { return a != r; }
        case 7u: { return a >= r; }
        default: { return true; }
    }
}

@fragment
fn fs(in: Out) -> @location(0) vec4<f32> {
    let t = textureSampleBias(tex, smp, in.uv, b.pixel.z);
    let stage_flags = b.modes.w;
    let color_mode = stage_flags & 3u;
    let alpha_mode = (stage_flags >> 2u) & 3u;
    let textured = (stage_flags >> 4u) & 1u;
    var rgb = t.rgb * in.color.rgb;
    if (color_mode == 1u) {
        rgb = in.color.rgb;
    } else if (color_mode == 2u) {
        rgb = t.rgb;
    }
    var a = t.a * in.color.a;
    if (alpha_mode == 1u) {
        a = in.color.a;
    } else if (alpha_mode == 2u) {
        a = t.a;
    }
    if (textured != 0u && b.modes.x != 0u && t.a == 0.0) {
        discard;
    }
    if (b.modes.y != 0u && !passes(b.modes.y, round(a * 255.0), bitcast<f32>(b.modes.z))) {
        discard;
    }
    return vec4<f32>(mix(b.fog_color.rgb, rgb, in.fog), a);
}
"#;

type PipelineKey = (wgpu::TextureFormat, Blend, Option<CompareFunction>, bool, CullMode);

/// The size of a batch's uniforms ([`batch_uniform_words`]).
const BATCH_BYTES: u64 = 208;

/// The effects quad-batch pass: pipelines, layouts, samplers, and a shared quad index buffer.
pub struct EffectPass {
    vertices: UploadBuffer,
    /// the batches' uniforms, each at the device's alignment
    batches: UploadBuffer,
    pipelines: Pipelines<PipelineKey>,
    layout: Option<(wgpu::BindGroupLayout, wgpu::BindGroupLayout, wgpu::PipelineLayout, wgpu::ShaderModule)>,
    samplers: HashMap<(bool, u16, AddressMode), wgpu::Sampler>,
    index_buffer: Option<(u32, wgpu::Buffer)>,
    white: Option<wgpu::TextureView>,
}

impl Default for EffectPass {
    fn default() -> EffectPass {
        EffectPass {
            vertices: UploadBuffer::new("renderer effects vertices", wgpu::BufferUsages::VERTEX),
            batches: UploadBuffer::new("renderer effects batches", wgpu::BufferUsages::UNIFORM),
            pipelines: Pipelines::default(),
            layout: None,
            samplers: HashMap::new(),
            index_buffer: None,
            white: None,
        }
    }
}

/// Quad batches ready to draw in the frame's pass.
pub(super) struct PreparedBatches {
    viewport: [f32; 4],
    vertices: Upload,
    indices: wgpu::Buffer,
    uniforms: wgpu::BindGroup,
    /// by the batch's index in the effects' list
    batches: HashMap<usize, PreparedBatch>,
}

struct PreparedBatch {
    pipeline: wgpu::RenderPipeline,
    material: wgpu::BindGroup,
    /// its uniforms' place
    uniforms: u32,
    depth_range: (f32, f32),
    first_vertex: i32,
    quads: u32,
}

impl PreparedBatches {
    /// Draws the batch `index`; the number of draw calls (0 for one not prepared).
    pub(super) fn draw(&self, pass: &mut FramePass, index: usize) -> u64 {
        let Some(batch) = self.batches.get(&index) else { return 0 };
        let ([x, y, w, h], (near, far)) = (self.viewport, batch.depth_range);
        pass.set_viewport(x, y, w, h, near.clamp(0.0, 1.0), far.clamp(0.0, 1.0));
        pass.set_pipeline(&batch.pipeline);
        pass.set_bind_group(0, &self.uniforms, &[batch.uniforms]);
        pass.set_bind_group(1, &batch.material, &[]);
        pass.set_vertex_buffer(0, self.vertices.slice());
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint16);
        pass.draw_indexed(0..batch.quads * 6, batch.first_vertex, 0..1);
        1
    }
}

impl EffectPass {
    fn layout(
        &mut self,
        device: &wgpu::Device,
    ) -> &(wgpu::BindGroupLayout, wgpu::BindGroupLayout, wgpu::PipelineLayout, wgpu::ShaderModule) {
        self.layout.get_or_insert_with(|| {
            let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
                binding,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty,
                count: None,
            };
            let batch = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("renderer effects batch"),
                entries: &[entry(
                    0,
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: true,
                        min_binding_size: None,
                    },
                )],
            });
            let material = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("renderer effects material"),
                entries: &[
                    entry(
                        0,
                        wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                    ),
                    entry(1, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
                ],
            });
            let pipeline = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("renderer effects"),
                bind_group_layouts: &[&batch, &material],
                push_constant_ranges: &[],
            });
            let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("renderer effects"),
                source: wgpu::ShaderSource::Wgsl(SHADER.into()),
            });
            (batch, material, pipeline, shader)
        })
    }

    fn pipeline(&mut self, device: &wgpu::Device, key: PipelineKey) -> wgpu::RenderPipeline {
        self.layout(device);
        let (_, _, layout, shader) = self.layout.as_ref().expect("the layout");
        self.pipelines.for_draw("effects", key, |key| Self::make_pipeline(device, layout, shader, key))
    }

    /// Makes the pipelines a match is known to use; how many.
    pub(super) fn prepare_pipelines(&mut self, device: &wgpu::Device, format: wgpu::TextureFormat) -> usize {
        self.layout(device);
        let (_, _, layout, shader) = self.layout.as_ref().expect("the layout");
        let keys = [Blend::Alpha, Blend::Add]
            .map(|blend| (format, blend, Some(CompareFunction::LessEqual), false, CullMode::None));
        self.pipelines.prepare(keys, |key| Self::make_pipeline(device, layout, shader, key))
    }

    fn make_pipeline(
        device: &wgpu::Device,
        layout: &wgpu::PipelineLayout,
        shader: &wgpu::ShaderModule,
        (format, blend, depth_test, depth_write, culling): PipelineKey,
    ) -> wgpu::RenderPipeline {
        let (src_factor, dst_factor) = blend_factors(blend);
        let blending = wgpu::BlendComponent { src_factor, dst_factor, operation: wgpu::BlendOperation::Add };
        let attrs = [
            wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x3, offset: 0, shader_location: 0 },
            wgpu::VertexAttribute { format: wgpu::VertexFormat::Uint32, offset: 12, shader_location: 1 },
            wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x2, offset: 16, shader_location: 2 },
        ];
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("renderer effects"),
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module: shader,
                entry_point: Some("vs"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: EFFECT_VERTEX_BYTES,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &attrs,
                }],
            },
            fragment: Some(wgpu::FragmentState {
                module: shader,
                entry_point: Some("fs"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState { color: blending, alpha: blending }),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: cull_face(culling),
                ..wgpu::PrimitiveState::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: depth_write,
                depth_compare: depth_test.map_or(wgpu::CompareFunction::Always, compare_function),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        })
    }

    fn sampler(&mut self, device: &wgpu::Device, s: TerrainSampler, mode: AddressMode) -> wgpu::Sampler {
        let key = (s.mip_linear, s.anisotropy, mode);
        if let Some(got) = self.samplers.get(&key) {
            return got.clone();
        }
        let mip = if s.mip_linear { wgpu::FilterMode::Linear } else { wgpu::FilterMode::Nearest };
        let address = match mode {
            AddressMode::Wrap => wgpu::AddressMode::Repeat,
            AddressMode::Clamp => wgpu::AddressMode::ClampToEdge,
            AddressMode::Mirror => wgpu::AddressMode::MirrorRepeat,
        };
        let made = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("renderer effects"),
            address_mode_u: address,
            address_mode_v: address,
            address_mode_w: address,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: mip,
            anisotropy_clamp: s.anisotropy.max(1),
            ..wgpu::SamplerDescriptor::default()
        });
        self.samplers.insert(key, made.clone());
        made
    }

    fn indices(&mut self, device: &wgpu::Device, quads: u32) -> wgpu::Buffer {
        let needed = quads.max(0x200);
        if let Some((cap, buf)) = &self.index_buffer {
            if *cap >= needed {
                return buf.clone();
            }
        }
        let bytes: Vec<u8> = quad_indices(needed).into_iter().flat_map(|i| i.to_le_bytes()).collect();
        let buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("renderer effects indices"),
            contents: &bytes,
            usage: wgpu::BufferUsages::INDEX,
        });
        self.index_buffer = Some((needed, buf.clone()));
        buf
    }

    /// Draws the quad batches named by `batch_indices` from `draws` into `targets`.
    pub fn draw_batches(
        &mut self,
        draws: &EffectDraws,
        batch_indices: &[usize],
        textures: &TextureLibrary,
        targets: &FrameTargets<'_>,
    ) -> u64 {
        let Some(batches) = self.prepare(draws, batch_indices, textures, targets) else { return 0 };
        let mut calls = 0;
        targets.draw(|pass| calls = batch_indices.iter().map(|&i| batches.draw(pass, i)).sum());
        calls
    }

    /// The quad batches named by `batch_indices` put on the device, in one buffer of vertices and one of uniforms;
    /// None when there is nothing to draw.
    pub(super) fn prepare(
        &mut self,
        draws: &EffectDraws,
        batch_indices: &[usize],
        textures: &TextureLibrary,
        targets: &FrameTargets<'_>,
    ) -> Option<PreparedBatches> {
        let max_quads = batch_indices.iter().map(|&i| draws.batches[i].quad_count).max().unwrap_or(0);
        if max_quads == 0 || draws.quad_vertices.is_empty() {
            return None;
        }
        let (device, queue) = (targets.device, targets.queue);
        targets.depth?;
        let viewport = scaled_viewport(draws.models.viewport, targets.logical, targets.physical)?;
        let indices = self.indices(device, max_quads);
        let white = self.white.get_or_insert_with(|| super::textures::white(device, queue)).clone();
        let vertex_bytes: Vec<u8> =
            draws.quad_vertices.iter().flat_map(|v| v.gpu()).flat_map(|w| w.to_le_bytes()).collect();
        let (vertices, _) = self.vertices.write(targets, &vertex_bytes);
        let stride = BATCH_BYTES.next_multiple_of(u64::from(device.limits().min_uniform_buffer_offset_alignment));
        let mut uniform_bytes = Vec::with_capacity(batch_indices.len() * stride as usize);
        for &i in batch_indices {
            let b = &draws.batches[i];
            let words = batch_uniform_words(
                &draws.models.camera_inverse,
                &draws.models.camera_to_clip,
                draws.models.viewport,
                &draws.models.states[b.state as usize],
                b,
            );
            uniform_bytes.extend(words.into_iter().flat_map(u32::to_le_bytes));
            uniform_bytes.resize(uniform_bytes.len().next_multiple_of(stride as usize), 0);
        }
        let (uniform_upload, _) = self.batches.write(targets, &uniform_bytes);
        let (batch_layout, _, _, _) = self.layout(device);
        let uniforms = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("renderer effects batches"),
            layout: batch_layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: uniform_upload.binding_of(BATCH_BYTES) }],
        });
        let views = textures.views(device, queue, batch_indices.iter().map(|&i| draws.batches[i].texture));
        let mut materials: HashMap<(Option<super::textures::TextureId>, AddressMode), wgpu::BindGroup> = HashMap::new();
        let mut batches = HashMap::with_capacity(batch_indices.len());
        for (place, &i) in batch_indices.iter().enumerate() {
            let b = &draws.batches[i];
            let s = &draws.models.states[b.state as usize];
            let pipeline =
                self.pipeline(device, (targets.color_format, s.blend, s.depth.test, s.depth.write, s.culling));
            let sampler = self.sampler(device, draws.sampler, b.address_mode);
            let (_, material_layout, _, _) = self.layout(device);
            let material = materials.entry((b.texture, b.address_mode)).or_insert_with(|| {
                let view = views.get(b.texture).unwrap_or(&white);
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("renderer effects material"),
                    layout: material_layout,
                    entries: &[
                        wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(view) },
                        wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&sampler) },
                    ],
                })
            });
            let batch = PreparedBatch {
                pipeline,
                material: material.clone(),
                uniforms: (place as u64 * stride) as u32,
                depth_range: s.depth.range,
                first_vertex: b.vertex_start as i32,
                quads: b.quad_count,
            };
            batches.insert(i, batch);
        }
        Some(PreparedBatches { viewport, vertices, indices, uniforms, batches })
    }
}
