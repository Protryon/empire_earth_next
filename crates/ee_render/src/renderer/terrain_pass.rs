//! The terrain pass (R3.2) on the device: the points texture (each map point's height and lit colour, uploaded by
//! chunk when new or changed), the window texture (the fog of war's visibility, the underwater ripple and the
//! water's wave of the visible points, per frame), and the frame's corners, drawn material by material. The water
//! (R3.3) is drawn later in the frame (`Pass::Water`) by the same pass over the same textures.
//!
//! Its states are the classic terrain draw's: alpha blending (source alpha, one minus source alpha, for colour and
//! alpha alike, as Direct3D 7 blends), depth LESS_EQUAL with writes over the view's depth range 0..1, no culling,
//! the texture modulating the corner colour (colour and alpha), linear vertex fog over the view's depth, and
//! Direct3D 7's pixel centres. The corner colour is made as the classic vertex's bytes (`lrintf(c * 255)`). The
//! water's are the same but for the depth: tested, not written (`EEROWater::RenderScene`'s z test only).
//!
//! Most of the terrain is a tile's base layer: alpha 1 at every corner under a texture without alpha. The long stretches
//! of it are drawn at their place in the order by a pipeline without blending ([`stretches`]): the same picture, and a
//! GPU that draws in tiles need not shade what a later opaque draw covers.

use std::collections::HashMap;
use std::ops::Range;

use wgpu::util::DeviceExt;

use super::pipelines::Pipelines;
use super::sky::scaled_viewport;
use super::targets::{FrameTargets, DEPTH_FORMAT};
use super::terrain::{uniforms, PointRect, TerrainCorner, TerrainDraw, TerrainSampler};
use super::textures::TextureLibrary;

const SHADER: &str = r#"
struct Terrain {
    camera_inverse: mat4x4<f32>,
    camera_to_clip: mat4x4<f32>,
    pixel: vec4<f32>,      // 1 / width, 1 / height, MIP bias
    fog: vec4<f32>,        // start, end, on
    fog_color: vec4<f32>,
    water: vec4<f32>,      // the water's lit colour
};
@group(0) @binding(0) var<uniform> u: Terrain;
@group(0) @binding(1) var points: texture_2d<f32>;
@group(0) @binding(2) var window: texture_2d<f32>;
@group(1) @binding(0) var tex: texture_2d<f32>;
@group(1) @binding(1) var smp: sampler;

struct In {
    @location(0) position: vec3<f32>,
    @location(1) flags: u32,
    @location(2) visibility_point: vec2<u32>,
    @location(3) alpha: f32,
    @location(4) uv: vec2<f32>,
    @location(5) constant: u32,
};

struct Out {
    // invariant: a border tile blended over its base layer passes the depth test at the same depth
    @invariant @builtin(position) position: vec4<f32>,
    @location(0) color: vec4<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) fog: f32,
    @location(3) lod_bias: f32,
};

fn byte(v: f32) -> f32 {
    return clamp(round(v * 255.0), 0.0, 255.0) / 255.0;
}

@vertex
fn vs(in: In) -> Out {
    var p = in.position;
    var color = vec3<f32>(0.0);
    let kind = (in.flags >> 1u) & 3u;
    if ((in.flags & 1u) != 0u) {
        let at = vec2<i32>(i32(p.x), i32(p.y));
        let point = textureLoad(points, at, 0);
        let frame = textureLoad(window, at, 0);
        p.z = select(point.x, frame.y, frame.z != 0.0);
        if ((in.flags & 32u) != 0u) {
            // the water's surface over the point: the wave
            p.z = frame.w;
        }
        if (kind == 0u) {
            color = point.yzw;
        }
    }
    if ((in.flags & 64u) != 0u) {
        color = u.water.rgb;
    }
    if (kind == 2u) {
        color = vec3<f32>(1.0);
    }
    if (kind == 3u) {
        color = unpack4x8unorm(in.constant).xyz;
    }
    var visibility = 1.0;
    if ((in.flags & 8u) != 0u) {
        visibility = textureLoad(window, vec2<i32>(in.visibility_point), 0).x;
    }
    var out: Out;
    if ((in.flags & 16u) != 0u) {
        out.color = vec4<f32>(0.0, 0.0, 0.0, byte(1.0 - visibility));
    } else {
        out.color = vec4<f32>(byte(color.x * visibility), byte(color.y * visibility), byte(color.z * visibility),
                              byte(in.alpha));
    }
    let camera = u.camera_inverse * vec4<f32>(p, 1.0);
    var clip = u.camera_to_clip * vec4<f32>(camera.xyz, 1.0);
    // Direct3D 7's pixel centres: half a pixel right and down
    clip.x = clip.x + u.pixel.x * clip.w;
    clip.y = clip.y - u.pixel.y * clip.w;
    out.position = clip;
    out.uv = in.uv;
    // The view's depth is the camera's y. No branch on the uniform: lavapipe (Mesa 22.3) would copy the shader at each
    // draw to fold it, and keep every copy (11 MB a second).
    let fog = clamp((u.fog.y - camera.y) / max(u.fog.y - u.fog.x, 1e-6), 0.0, 1.0);
    out.fog = select(1.0, fog, u.fog.z != 0.0);
    out.lod_bias = select(u.pixel.z, 0.0, (in.flags & 128u) != 0u);
    return out;
}

@fragment
fn fs(in: Out) -> @location(0) vec4<f32> {
    let c = textureSampleBias(tex, smp, in.uv, in.lod_bias) * in.color;
    return vec4<f32>(mix(u.fog_color.rgb, c.rgb, in.fog), c.a);
}

@fragment
fn fs_opaque(in: Out) -> @location(0) vec4<f32> {
    let c = textureSampleBias(tex, smp, in.uv, in.lod_bias).rgb * in.color.rgb;
    return vec4<f32>(mix(u.fog_color.rgb, c, in.fog), 1.0);
}
"#;

/// A texture of the points' kind: RGBA 32-bit floats, read with `textureLoad`.
fn float_texture(device: &wgpu::Device, label: &str, size: (u32, u32)) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d { width: size.0.max(1), height: size.1.max(1), depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba32Float,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

fn write_rect(queue: &wgpu::Queue, texture: &wgpu::Texture, rect: PointRect, texels: &[[f32; 4]]) {
    if rect.w == 0 || rect.h == 0 || texels.len() != (rect.w * rect.h) as usize {
        return;
    }
    let bytes: Vec<u8> = texels.iter().flatten().flat_map(|v| v.to_le_bytes()).collect();
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d { x: rect.x, y: rect.y, z: 0 },
            aspect: wgpu::TextureAspect::All,
        },
        &bytes,
        wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(rect.w * 16), rows_per_image: Some(rect.h) },
        wgpu::Extent3d { width: rect.w, height: rect.h, depth_or_array_layers: 1 },
    );
}

/// What a pipeline draws: its depth, blending, and primitive topology states.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Kind {
    /// the terrain: depth LESS_EQUAL, written
    Terrain,
    /// the terrain where its alpha is 1: as [`Kind::Terrain`], replace blend
    Opaque,
    /// the highlights: no depth test, not written
    Highlight,
    /// the water: depth LESS_EQUAL, not written
    Water,
    /// editor grid, map grid-run lines, and 3D polylines: LineList, depth LESS (not written), replace blend
    Grid,
}

impl Kind {
    /// Whether it writes depth, and its depth test.
    pub(crate) fn depth(self) -> (bool, wgpu::CompareFunction) {
        match self {
            Kind::Terrain | Kind::Opaque => (true, wgpu::CompareFunction::LessEqual),
            Kind::Highlight => (false, wgpu::CompareFunction::Always),
            Kind::Water => (false, wgpu::CompareFunction::LessEqual),
            Kind::Grid => (false, wgpu::CompareFunction::Less),
        }
    }

    pub(crate) fn topology(self) -> wgpu::PrimitiveTopology {
        match self {
            Kind::Grid => wgpu::PrimitiveTopology::LineList,
            _ => wgpu::PrimitiveTopology::TriangleList,
        }
    }
}

/// The points and window textures of one grid size.
struct Grid {
    size: (u32, u32),
    points: wgpu::Texture,
    window: wgpu::Texture,
}

/// The terrain pass: its pipelines by target format, layouts, samplers, the grid's textures, the white texture.
#[derive(Default)]
pub struct TerrainPass {
    /// by target format and kind
    pipelines: Pipelines<(wgpu::TextureFormat, Kind)>,
    layout: Option<(wgpu::BindGroupLayout, wgpu::BindGroupLayout, wgpu::PipelineLayout, wgpu::ShaderModule)>,
    samplers: HashMap<(bool, u16), wgpu::Sampler>,
    point_sampler: Option<wgpu::Sampler>,
    line_sampler: Option<wgpu::Sampler>,
    grid: Option<Grid>,
    white: Option<wgpu::TextureView>,
    stats: DrawStats,
}

/// A material as the pass binds it.
struct Material {
    group: wgpu::BindGroup,
    /// every texel is fully opaque
    opaque: bool,
}

/// The draws of a frame's terrain and their polygons, and those of them drawn opaque (the frame timer's line).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DrawStats {
    pub draws: u64,
    pub polygons: u64,
    pub opaque_draws: u64,
    pub opaque_polygons: u64,
}

impl DrawStats {
    fn add(&mut self, corners: &Range<u32>, opaque: bool) {
        let polygons = u64::from(corners.end - corners.start) / 3;
        self.draws += 1;
        self.polygons += polygons;
        self.opaque_draws += u64::from(opaque);
        self.opaque_polygons += if opaque { polygons } else { 0 };
    }
}

/// The fewest polygons in a row that are worth a draw without blending of their own.
const OPAQUE_STRETCH: usize = 64;

/// A material's corners in their order as stretches drawn alike: whether every corner's alpha is 1 (under a texture
/// that is `opaque`). An opaque stretch shorter than [`OPAQUE_STRETCH`] polygons stays in the blended draw around it.
fn stretches(corners: &[TerrainCorner], range: Range<u32>, opaque: bool) -> Vec<(Range<u32>, bool)> {
    if !opaque {
        return vec![(range, false)];
    }
    let polygons = corners[range.start as usize..range.end as usize].chunks(3);
    let solid: Vec<bool> = polygons.map(|polygon| polygon.iter().all(|c| c.alpha == Some(1.0))).collect();
    let mut out: Vec<(Range<u32>, bool)> = Vec::new();
    let mut start = range.start;
    for same in solid.chunk_by(|a, b| a == b) {
        let end = (start + same.len() as u32 * 3).min(range.end);
        // (a material that is opaque throughout costs no further draw)
        let opaque = same[0] && same.len() >= OPAQUE_STRETCH.min(solid.len());
        match out.last_mut() {
            Some((last, false)) if !opaque => last.end = end,
            _ => out.push((start..end, opaque)),
        }
        start = end;
    }
    out
}

impl TerrainPass {
    /// Whether the pass's points texture is of `size` (else the next draw makes it again, empty: the description's
    /// point cache must start over).
    pub fn holds(&self, size: (u32, u32)) -> bool {
        self.grid.as_ref().is_some_and(|g| g.size == size)
    }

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
            let float_texture = |filterable| wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            };
            let frame = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("renderer terrain frame"),
                entries: &[
                    entry(
                        0,
                        wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: None,
                        },
                    ),
                    entry(1, float_texture(false)),
                    entry(2, float_texture(false)),
                ],
            });
            let material = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("renderer terrain material"),
                entries: &[
                    entry(0, float_texture(true)),
                    entry(1, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
                ],
            });
            let pipeline = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("renderer terrain"),
                bind_group_layouts: &[&frame, &material],
                push_constant_ranges: &[],
            });
            let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("renderer terrain"),
                source: wgpu::ShaderSource::Wgsl(SHADER.into()),
            });
            (frame, material, pipeline, module)
        })
    }

    fn pipeline(&mut self, device: &wgpu::Device, format: wgpu::TextureFormat, kind: Kind) -> wgpu::RenderPipeline {
        self.layout(device);
        let (_, _, layout, module) = self.layout.as_ref().expect("the layout");
        self.pipelines.for_draw("terrain", (format, kind), |key| Self::make_pipeline(device, layout, module, key))
    }

    /// Makes the pipelines a match is known to use; how many. The grid's is made when it is first shown.
    pub(super) fn prepare(&mut self, device: &wgpu::Device, format: wgpu::TextureFormat) -> usize {
        self.layout(device);
        let (_, _, layout, module) = self.layout.as_ref().expect("the layout");
        let keys = [Kind::Terrain, Kind::Opaque, Kind::Highlight, Kind::Water].map(|kind| (format, kind));
        self.pipelines.prepare(keys, |key| Self::make_pipeline(device, layout, module, key))
    }

    fn make_pipeline(
        device: &wgpu::Device,
        layout: &wgpu::PipelineLayout,
        module: &wgpu::ShaderModule,
        (format, kind): (wgpu::TextureFormat, Kind),
    ) -> wgpu::RenderPipeline {
        // Direct3D 7 blends alpha with the colour's factors
        let blend = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::SrcAlpha,
            dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
            operation: wgpu::BlendOperation::Add,
        };
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("renderer terrain"),
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: 40,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![
                        0 => Float32x3, 1 => Uint32, 2 => Uint32x2, 3 => Float32, 4 => Float32x2, 5 => Uint32
                    ],
                }],
            },
            primitive: wgpu::PrimitiveState { topology: kind.topology(), cull_mode: None, ..Default::default() },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: kind.depth().0,
                depth_compare: kind.depth().1,
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module,
                entry_point: Some(if kind == Kind::Opaque { "fs_opaque" } else { "fs" }),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: if matches!(kind, Kind::Grid | Kind::Opaque) {
                        None
                    } else {
                        Some(wgpu::BlendState { color: blend, alpha: blend })
                    },
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview: None,
            cache: None,
        })
    }

    fn sampler(&mut self, device: &wgpu::Device, s: TerrainSampler) -> wgpu::Sampler {
        self.samplers
            .entry((s.mip_linear, s.anisotropy))
            .or_insert_with(|| {
                let linear = s.mip_linear || s.anisotropy > 1;
                device.create_sampler(&wgpu::SamplerDescriptor {
                    label: Some("renderer terrain"),
                    address_mode_u: wgpu::AddressMode::ClampToEdge,
                    address_mode_v: wgpu::AddressMode::ClampToEdge,
                    address_mode_w: wgpu::AddressMode::ClampToEdge,
                    mag_filter: wgpu::FilterMode::Linear,
                    min_filter: wgpu::FilterMode::Linear,
                    mipmap_filter: if linear { wgpu::FilterMode::Linear } else { wgpu::FilterMode::Nearest },
                    lod_min_clamp: 0.0,
                    lod_max_clamp: 32.0,
                    anisotropy_clamp: s.anisotropy.max(1),
                    ..Default::default()
                })
            })
            .clone()
    }

    /// The grid's textures for `size`, made again (empty) when the size changed.
    fn grid(&mut self, device: &wgpu::Device, size: (u32, u32)) -> &Grid {
        if !self.holds(size) {
            self.grid = Some(Grid {
                size,
                points: float_texture(device, "renderer terrain points", size),
                window: float_texture(device, "renderer terrain window", size),
            });
        }
        self.grid.as_ref().expect("the grid")
    }

    /// Uploads the frame's chunks and window, then draws the terrain into the targets; the number of draw calls.
    pub fn draw(&mut self, t: &TerrainDraw, textures: &TextureLibrary, targets: &FrameTargets<'_>) -> u64 {
        let (device, queue) = (targets.device, targets.queue);
        if t.points.0 == 0 || t.points.1 == 0 {
            return 0;
        }
        {
            let grid = self.grid(device, t.points);
            for chunk in &t.chunks {
                write_rect(queue, &grid.points, chunk.rect, &chunk.texels);
            }
            write_rect(queue, &grid.window, t.window.rect, &t.window.texels);
        }
        if t.draws.is_empty() && t.highlights.is_empty() && t.grid_draws.is_empty() {
            return 0;
        }
        let Some(frame) = self.frame_group(targets, t) else { return 0 };
        let pipeline = self.pipeline(device, targets.color_format, Kind::Terrain);
        let opaque_pipeline = self.pipeline(device, targets.color_format, Kind::Opaque);
        let highlight_pipeline = self.pipeline(device, targets.color_format, Kind::Highlight);
        let grid_pipeline = (!t.grid_draws.is_empty()).then(|| self.pipeline(device, targets.color_format, Kind::Grid));
        let groups =
            self.material_groups(targets, textures, t.sampler, t.draws.iter().map(|d| (d.texture, d.point_sample)));
        let white = self.material_groups(targets, textures, t.sampler, [(None, false)]).remove(0);
        let grid_groups = if t.grid_draws.is_empty() {
            Vec::new()
        } else {
            self.line_material_groups(targets, textures, t.grid_draws.iter().map(|d| d.texture))
        };
        let highlights_from = t.corners.len() as u32;
        let grid_from = highlights_from + t.highlights.len() as u32;
        let vertex_buffer =
            terrain_corner_buffer(device, &t.corners, &t.draws, t.highlights.iter().chain(&t.grid_corners));
        let mut stats = DrawStats::default();
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        {
            let mut pass = begin(&mut encoder, targets, &frame);
            pass.set_bind_group(0, &frame.group, &[]);
            pass.set_vertex_buffer(0, vertex_buffer.slice(..));
            let mut set = None;
            for (d, material) in t.draws.iter().zip(&groups) {
                pass.set_bind_group(1, &material.group, &[]);
                for (corners, opaque) in stretches(&t.corners, d.corners.clone(), material.opaque) {
                    if set.replace(opaque) != Some(opaque) {
                        pass.set_pipeline(if opaque { &opaque_pipeline } else { &pipeline });
                    }
                    stats.add(&corners, opaque);
                    pass.draw(corners, 0..1);
                }
            }
            if !t.highlights.is_empty() {
                pass.set_pipeline(&highlight_pipeline);
                pass.set_bind_group(1, &white.group, &[]);
                pass.draw(highlights_from..highlights_from + t.highlights.len() as u32, 0..1);
            }
            if let Some(grid_pipeline) = &grid_pipeline {
                let [x, y, w, h] = frame.viewport;
                pass.set_viewport(x, y, w, h, 0.0, 0.0);
                pass.set_pipeline(grid_pipeline);
                for (d, group) in t.grid_draws.iter().zip(&grid_groups) {
                    pass.set_bind_group(1, group, &[]);
                    pass.draw(grid_from + d.corners.start..grid_from + d.corners.end, 0..1);
                }
            }
        }
        queue.submit(Some(encoder.finish()));
        self.stats = stats;
        stats.draws + u64::from(!t.highlights.is_empty()) + t.grid_draws.len() as u64
    }

    /// What the last terrain drawn was made of.
    pub(super) fn draw_stats(&self) -> DrawStats {
        self.stats
    }

    /// Draws the frame's water (`t.water`) into the targets over the textures the terrain's draw uploaded this frame;
    /// the number of draw calls.
    pub fn draw_water(&mut self, t: &TerrainDraw, textures: &TextureLibrary, targets: &FrameTargets<'_>) -> u64 {
        let Some(water) = t.water.as_ref() else { return 0 };
        if water.draws.is_empty() || !self.holds(t.points) {
            return 0;
        }
        let Some(frame) = self.frame_group(targets, t) else { return 0 };
        let device = targets.device;
        let pipeline = self.pipeline(device, targets.color_format, Kind::Water);
        let groups =
            self.material_groups(targets, textures, t.sampler, water.draws.iter().map(|d| (d.texture, d.point_sample)));
        let vertex_buffer = corner_buffer(device, water.corners.iter());
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        {
            let mut pass = begin(&mut encoder, targets, &frame);
            pass.set_pipeline(&pipeline);
            pass.set_bind_group(0, &frame.group, &[]);
            pass.set_vertex_buffer(0, vertex_buffer.slice(..));
            for (d, material) in water.draws.iter().zip(&groups) {
                pass.set_bind_group(1, &material.group, &[]);
                pass.draw(d.corners.clone(), 0..1);
            }
        }
        targets.queue.submit(Some(encoder.finish()));
        water.draws.len() as u64
    }

    /// The frame's bind group (the uniforms, the grid's textures) and the scaled view rectangle; None without a depth
    /// target, a grid or a view on the target.
    fn frame_group<'t>(&mut self, targets: &FrameTargets<'t>, t: &TerrainDraw) -> Option<FrameBinding<'t>> {
        let depth = targets.depth?;
        let viewport = scaled_viewport(t.viewport, targets.logical, targets.physical)?;
        let device = targets.device;
        self.layout(device);
        let grid = self.grid.as_ref()?;
        let uniform_bytes: Vec<u8> = uniforms(t).iter().flat_map(|v| v.to_le_bytes()).collect();
        let uniform = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("renderer terrain"),
            contents: &uniform_bytes,
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let (points_view, window_view) = (
            grid.points.create_view(&wgpu::TextureViewDescriptor::default()),
            grid.window.create_view(&wgpu::TextureViewDescriptor::default()),
        );
        let (frame_layout, _, _, _) = self.layout.as_ref()?;
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("renderer terrain frame"),
            layout: frame_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: uniform.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&points_view) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&window_view) },
            ],
        });
        Some(FrameBinding { group, depth, viewport })
    }

    /// A material bind group per texture (None: the white texture, untextured), sampled as `sampler` says (or with
    /// `point_sampler` when `point_sample` is true, matching `load_cliff_textures` on space maps).
    fn material_groups(
        &mut self,
        targets: &FrameTargets<'_>,
        textures: &TextureLibrary,
        sampler: TerrainSampler,
        materials: impl IntoIterator<Item = (Option<super::textures::TextureId>, bool), IntoIter: Clone>,
    ) -> Vec<Material> {
        let (device, queue) = (targets.device, targets.queue);
        let sampler = self.sampler(device, sampler);
        let point_sampler = self
            .point_sampler
            .get_or_insert_with(|| {
                device.create_sampler(&wgpu::SamplerDescriptor {
                    label: Some("renderer terrain point"),
                    address_mode_u: wgpu::AddressMode::ClampToEdge,
                    address_mode_v: wgpu::AddressMode::ClampToEdge,
                    address_mode_w: wgpu::AddressMode::ClampToEdge,
                    mag_filter: wgpu::FilterMode::Nearest,
                    min_filter: wgpu::FilterMode::Nearest,
                    mipmap_filter: wgpu::FilterMode::Nearest,
                    lod_min_clamp: 0.0,
                    lod_max_clamp: 32.0,
                    anisotropy_clamp: 1,
                    ..Default::default()
                })
            })
            .clone();
        let white = self.white.get_or_insert_with(|| super::textures::white(device, queue)).clone();
        let (_, material_layout, _, _) = self.layout(device);
        let materials = materials.into_iter();
        let views = textures.views(device, queue, materials.clone().map(|(texture, _)| texture));
        materials
            .map(|(texture, point_sample)| {
                let view = views.get(texture).unwrap_or(&white);
                let smp = if point_sample { &point_sampler } else { &sampler };
                let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("renderer terrain material"),
                    layout: material_layout,
                    entries: &[
                        wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(view) },
                        wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(smp) },
                    ],
                });
                Material { group, opaque: views.opaque(texture) }
            })
            .collect()
    }

    /// A material bind group per 3D line batch (Nearest + Repeat sampler, matching `AreaEffect` / `CircleAreaEffect`).
    fn line_material_groups(
        &mut self,
        targets: &FrameTargets<'_>,
        textures: &TextureLibrary,
        materials: impl IntoIterator<Item = Option<super::textures::TextureId>, IntoIter: Clone>,
    ) -> Vec<wgpu::BindGroup> {
        let (device, queue) = (targets.device, targets.queue);
        let sampler = self
            .line_sampler
            .get_or_insert_with(|| {
                device.create_sampler(&wgpu::SamplerDescriptor {
                    label: Some("renderer terrain lines"),
                    address_mode_u: wgpu::AddressMode::Repeat,
                    address_mode_v: wgpu::AddressMode::Repeat,
                    address_mode_w: wgpu::AddressMode::Repeat,
                    mag_filter: wgpu::FilterMode::Nearest,
                    min_filter: wgpu::FilterMode::Nearest,
                    mipmap_filter: wgpu::FilterMode::Nearest,
                    ..Default::default()
                })
            })
            .clone();
        let white = self.white.get_or_insert_with(|| super::textures::white(device, queue)).clone();
        let (_, material_layout, _, _) = self.layout(device);
        let materials = materials.into_iter();
        let views = textures.views(device, queue, materials.clone());
        materials
            .map(|texture| {
                let view = views.get(texture).unwrap_or(&white);
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("renderer terrain line material"),
                    layout: material_layout,
                    entries: &[
                        wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(view) },
                        wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&sampler) },
                    ],
                })
            })
            .collect()
    }
}

/// A draw's frame: its bind group, the depth target, the view rectangle in physical pixels.
struct FrameBinding<'t> {
    group: wgpu::BindGroup,
    depth: &'t wgpu::TextureView,
    viewport: [f32; 4],
}

/// The terrain corners' vertex buffer, setting `flags` bit 7 (`no_mip_bias`) on corners belonging to `point_sample`
/// draws, followed by `extra` (highlights and grid lines).
fn terrain_corner_buffer<'c>(
    device: &wgpu::Device,
    corners: &[TerrainCorner],
    draws: &[super::terrain::MaterialDraw],
    extra: impl Iterator<Item = &'c TerrainCorner>,
) -> wgpu::Buffer {
    let mut gpu_corners: Vec<[u32; 10]> = corners.iter().map(|c| c.gpu()).collect();
    for d in draws {
        if d.point_sample {
            for w in &mut gpu_corners[d.corners.start as usize..d.corners.end as usize] {
                w[3] |= 128;
            }
        }
    }
    let vertices: Vec<u8> =
        gpu_corners.into_iter().chain(extra.map(|c| c.gpu())).flatten().flat_map(|w| w.to_le_bytes()).collect();
    device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("renderer terrain corners"),
        contents: &vertices,
        usage: wgpu::BufferUsages::VERTEX,
    })
}

/// The corners' vertex buffer.
fn corner_buffer<'c>(device: &wgpu::Device, corners: impl Iterator<Item = &'c TerrainCorner>) -> wgpu::Buffer {
    let vertices: Vec<u8> = corners.flat_map(|c| c.gpu()).flat_map(|w| w.to_le_bytes()).collect();
    device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("renderer terrain corners"),
        contents: &vertices,
        usage: wgpu::BufferUsages::VERTEX,
    })
}

/// A render pass loading and storing the frame's colour and depth, over the view rectangle.
fn begin<'e>(
    encoder: &'e mut wgpu::CommandEncoder,
    targets: &FrameTargets<'_>,
    frame: &FrameBinding<'_>,
) -> wgpu::RenderPass<'e> {
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("renderer terrain"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: targets.color,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
        })],
        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
            view: frame.depth,
            depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store }),
            stencil_ops: None,
        }),
        timestamp_writes: None,
        occlusion_query_set: None,
    });
    let [x, y, w, h] = frame.viewport;
    pass.set_viewport(x, y, w, h, 0.0, 1.0);
    pass
}

#[cfg(test)]
mod stretch_tests {
    use super::*;
    use crate::renderer::terrain::{CornerAt, CornerColor};

    fn polygons(alphas: &[(usize, Option<f32>)]) -> Vec<TerrainCorner> {
        let corner = |alpha| TerrainCorner {
            at: CornerAt::Point(0, 0),
            color: CornerColor::Lit,
            visibility: None,
            alpha,
            uv: [0.0; 2],
        };
        alphas.iter().flat_map(|&(count, alpha)| std::iter::repeat_n(corner(alpha), count * 3)).collect()
    }

    #[test]
    fn long_opaque_stretches_are_drawn_on_their_own() {
        let long = OPAQUE_STRETCH;
        let (one, half) = (Some(1.0), Some(0.5));
        let all = |alphas: &[(usize, Option<f32>)], opaque| {
            let corners = polygons(alphas);
            let len = corners.len() as u32;
            let found = stretches(&corners, 0..len, opaque);
            assert_eq!(found.iter().flat_map(|(r, _)| r.clone()).collect::<Vec<_>>(), (0..len).collect::<Vec<_>>());
            found.into_iter().map(|(r, opaque)| (r.len() / 3, opaque)).collect::<Vec<_>>()
        };
        assert_eq!(all(&[(2, one)], true), [(2, true)], "a whole material, however short");
        assert_eq!(all(&[(2, one)], false), [(2, false)], "a texture with holes");
        assert_eq!(all(&[(2, None)], true), [(2, false)], "the fog's own alpha");
        assert_eq!(all(&[(2, one), (3, half), (long - 1, one), (1, half)], true), [(long + 5, false)], "short ones");
        assert_eq!(all(&[(long, one), (3, half), (2, one)], true), [(long, true), (5, false)]);
        assert_eq!(all(&[(1, half), (long, one), (1, half), (long, one)], true).len(), 4);
        // a later material's corners
        assert_eq!(stretches(&polygons(&[(4, half), (2, one)]), 12..18, true), [(12..18, true)]);
    }

    #[test]
    fn one_corner_below_alpha_one_makes_its_polygon_blended() {
        let mut corners = polygons(&[(1, Some(1.0))]);
        corners[2].alpha = Some(0.999);
        assert_eq!(stretches(&corners, 0..3, true), [(0..3, false)]);
    }
}
